use std::fs;
use std::future;
use std::io;
use std::path::Path;
use std::str;

use tokio::io::BufReader;
use tokio::process::{Child, ChildStdout};

use super::child;
use crate::util::lines::read_line;

pub(super) const BANDS: usize = 5;
const FULL_SCALE: u64 = 1000;
pub(super) const QUIET_LIFT: f64 = 0.65;
const CONFIG_FILE_NAME: &str = "mars-media-cava.conf";
const WAVE_FRAMES_PER_SECOND: u32 = 20;
const WAVE_NOISE_REDUCTION: u32 = 77;
const BEAT_FRAMES_PER_SECOND: u32 = 60;
const BEAT_NOISE_REDUCTION: u32 = 45;
const CONFIG: &str = "[general]
bars = 5
framerate = FRAMES_PER_SECOND
[input]
method = pipewire
source = auto
[output]
method = raw
raw_target = /dev/stdout
data_format = ascii
channels = mono
ascii_max_range = 1000
bar_delimiter = 59
frame_delimiter = 10
[smoothing]
noise_reduction = NOISE_REDUCTION
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pace {
    Wave,
    Beat,
}

impl Pace {
    fn frames_per_second(self) -> u32 {
        match self {
            Pace::Wave => WAVE_FRAMES_PER_SECOND,
            Pace::Beat => BEAT_FRAMES_PER_SECOND,
        }
    }

    pub(super) fn frame_secs(self) -> f64 {
        f64::from(self.frames_per_second()).recip()
    }

    fn config(self) -> String {
        let noise_reduction = match self {
            Pace::Wave => WAVE_NOISE_REDUCTION,
            Pace::Beat => BEAT_NOISE_REDUCTION,
        };
        CONFIG
            .replace("FRAMES_PER_SECOND", &self.frames_per_second().to_string())
            .replace("NOISE_REDUCTION", &noise_reduction.to_string())
    }
}

pub(super) type Levels = [f64; BANDS];

pub(super) const SILENT: Levels = [0.0; BANDS];

fn band_level(digits: &[u8]) -> f64 {
    let raw = str::from_utf8(digits)
        .ok()
        .and_then(|d| d.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    (raw.min(FULL_SCALE) as f64 / FULL_SCALE as f64).powf(QUIET_LIFT)
}

#[must_use]
pub(super) fn levels_of(line: &[u8]) -> Option<Levels> {
    let bands: Vec<f64> = line
        .split(|b| !b.is_ascii_digit())
        .filter(|digits| !digits.is_empty())
        .map(band_level)
        .collect();
    bands.try_into().ok()
}

struct Cava {
    pace: Pace,
    _process: Child,
    output: BufReader<ChildStdout>,
    line: Vec<u8>,
}

impl Cava {
    fn start(pace: Pace, runtime: &Path) -> io::Result<Cava> {
        let config = runtime.join(CONFIG_FILE_NAME);
        fs::write(&config, pace.config())?;
        let mut process = child::helper("cava").arg("-p").arg(&config).spawn()?;
        let output = process.stdout.take().expect("cava's stdout is piped");
        Ok(Cava {
            pace,
            _process: process,
            output: BufReader::new(output),
            line: Vec::new(),
        })
    }
}

#[derive(Default)]
enum State {
    #[default]
    Off,
    Running(Box<Cava>),
    Ended,
}

#[derive(Default)]
pub(super) struct Wave {
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    None,
    Started,
    Silenced,
}

impl Wave {
    pub(super) fn run(&mut self, wanted: Option<Pace>, runtime: &Path) -> Change {
        match (&self.state, wanted) {
            (State::Off, Some(pace)) => self.start(pace, runtime),
            (State::Running(cava), Some(pace)) if cava.pace != pace => self.start(pace, runtime),
            (State::Running(_), None) => {
                self.state = State::Off;
                Change::Silenced
            }
            (State::Ended, None) => {
                self.state = State::Off;
                Change::None
            }
            _ => Change::None,
        }
    }

    fn start(&mut self, pace: Pace, runtime: &Path) -> Change {
        match Cava::start(pace, runtime) {
            Ok(cava) => {
                self.state = State::Running(Box::new(cava));
                Change::Started
            }
            Err(e) => {
                log::info!("media: no wave, cava didn't start: {e}");
                self.state = State::Ended;
                Change::None
            }
        }
    }

    pub(super) fn pace(&self) -> Option<Pace> {
        match &self.state {
            State::Running(cava) => Some(cava.pace),
            State::Off | State::Ended => None,
        }
    }

    pub(super) async fn next_levels(&mut self) -> Levels {
        let State::Running(cava) = &mut self.state else {
            return future::pending().await;
        };
        loop {
            match read_line(&mut cava.output, &mut cava.line).await {
                Ok(true) => {
                    let levels = levels_of(&cava.line);
                    cava.line.clear();
                    if let Some(levels) = levels {
                        return levels;
                    }
                }
                Ok(false) => break,
                Err(e) => {
                    log::info!("media: reading cava: {e}");
                    break;
                }
            }
        }
        self.state = State::Ended;
        SILENT
    }
}

#[cfg(test)]
mod goldens {
    use serde_json::Value;

    use super::*;

    const GOLDENS: &str = include_str!("../../../../goldens/media_panel.jsonl");

    #[test]
    fn band_levels_against_their_python() {
        let mut checked = 0;
        for line in GOLDENS.lines() {
            let case: Value = serde_json::from_str(line).unwrap();
            if case["case"] != "wave" {
                continue;
            }
            let levels = levels_of(case["line"].as_str().unwrap().as_bytes()).unwrap_or(SILENT);
            assert_eq!(Value::from(levels.to_vec()), case["levels"], "{case}");
            checked += 1;
        }
        assert_eq!(checked, 10);
    }
}
