use std::fmt;
use std::io;
use std::io::ErrorKind;
use std::process::ExitStatus;
use std::process::Stdio;
use std::time::Duration;

use thiserror::Error;
use tokio::process::Command;

const PROGRAM: &str = "ddcutil";
const BRIGHTNESS: &str = "10";
const GIVES_UP_AFTER: Duration = Duration::from_secs(3);
const DISPLAY_HEADING: &str = "Display ";
const BUS_FIELD: &str = "I2C bus:";
const CONNECTOR_FIELD: &str = "DRM connector:";
const BUS_PATH: &str = "/dev/i2c-";
const CARD_PREFIX: &str = "card";
const READING_HEADING: &str = "VCP";
const CONTINUOUS: &str = "C";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct I2cBus(pub(super) u32);

impl fmt::Display for I2cBus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Detected {
    pub(super) connector: String,
    pub(super) bus: I2cBus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Reading {
    pub(super) level: i64,
    pub(super) max: i64,
}

#[derive(Debug, Error)]
pub(super) enum DdcError {
    #[error("ddcutil isn't installed")]
    Missing,
    #[error("ddcutil: {0}")]
    Spawn(io::Error),
    #[error("ddcutil gave no answer in {:?}", GIVES_UP_AFTER)]
    TimedOut,
    #[error("ddcutil failed ({0})")]
    Failed(ExitStatus),
    #[error("ddcutil's answer didn't read: {0:?}")]
    Unreadable(String),
}

pub(super) async fn detect() -> Result<Vec<Detected>, DdcError> {
    Ok(detected(&ddcutil(&["detect", "--terse"]).await?))
}

pub(super) async fn read_brightness(bus: I2cBus) -> Result<Reading, DdcError> {
    let bus = bus.to_string();
    let answer = ddcutil(&["getvcp", BRIGHTNESS, "--terse", "--bus", &bus]).await?;
    reading(&answer).ok_or(DdcError::Unreadable(answer))
}

pub(super) async fn set_brightness(bus: I2cBus, level: i64) -> Result<(), DdcError> {
    let (bus, level) = (bus.to_string(), level.to_string());
    ddcutil(&["setvcp", BRIGHTNESS, &level, "--noverify", "--bus", &bus]).await?;
    Ok(())
}

async fn ddcutil(args: &[&str]) -> Result<String, DdcError> {
    let running = Command::new(PROGRAM)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => DdcError::Missing,
            _ => DdcError::Spawn(error),
        })?;
    let output = tokio::time::timeout(GIVES_UP_AFTER, running.wait_with_output())
        .await
        .map_err(|_elapsed| DdcError::TimedOut)?
        .map_err(DdcError::Spawn)?;
    if !output.status.success() {
        return Err(DdcError::Failed(output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[derive(Default)]
struct DisplayBlock {
    connector: Option<String>,
    bus: Option<I2cBus>,
}

impl DisplayBlock {
    fn read(&mut self, line: &str) {
        if let Some(bus) = line.strip_prefix(BUS_FIELD) {
            self.bus = bus_of(bus.trim());
        } else if let Some(connector) = line.strip_prefix(CONNECTOR_FIELD) {
            self.connector = connector_of(connector.trim());
        }
    }

    fn finished(self) -> Option<Detected> {
        Some(Detected {
            connector: self.connector?,
            bus: self.bus?,
        })
    }
}

#[must_use]
fn detected(text: &str) -> Vec<Detected> {
    let mut found = Vec::new();
    let mut block: Option<DisplayBlock> = None;
    for line in text.lines() {
        let is_heading = !line.trim().is_empty() && !line.starts_with(char::is_whitespace);
        if is_heading {
            found.extend(block.take().and_then(DisplayBlock::finished));
            block = line
                .starts_with(DISPLAY_HEADING)
                .then(DisplayBlock::default);
        } else if let Some(open) = block.as_mut() {
            open.read(line.trim());
        }
    }
    found.extend(block.and_then(DisplayBlock::finished));
    found
}

fn bus_of(path: &str) -> Option<I2cBus> {
    path.strip_prefix(BUS_PATH)?.parse().ok().map(I2cBus)
}

fn connector_of(drm: &str) -> Option<String> {
    let name = match drm.split_once('-') {
        Some((card, name)) if card.starts_with(CARD_PREFIX) => name,
        _ => drm,
    };
    (!name.is_empty()).then(|| name.to_owned())
}

#[must_use]
fn reading(text: &str) -> Option<Reading> {
    text.lines().find_map(reading_of_line)
}

fn reading_of_line(line: &str) -> Option<Reading> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let [READING_HEADING, BRIGHTNESS, CONTINUOUS, level, max] = words.as_slice() else {
        return None;
    };
    let level: i64 = level.parse().ok()?;
    let max: i64 = max.parse().ok()?;
    (max > 0).then(|| Reading {
        level: level.clamp(0, max),
        max,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DETECTED: &str = include_str!("../../../../tests/fixtures/ddcutil/detect.txt");
    const NONE_DETECTED: &str = include_str!("../../../../tests/fixtures/ddcutil/detect-none.txt");
    const READ: &str = include_str!("../../../../tests/fixtures/ddcutil/getvcp.txt");

    fn display(connector: &str, bus: u32) -> Detected {
        Detected {
            connector: connector.into(),
            bus: I2cBus(bus),
        }
    }

    #[test]
    fn only_displays_that_answer_are_detected_by_their_hyprland_name() {
        assert_eq!(
            detected(DETECTED),
            [display("DP-1", 14), display("HDMI-A-1", 15)]
        );
    }

    #[test]
    fn no_displays_and_garbage_detect_nothing() {
        assert_eq!(detected(NONE_DETECTED), []);
        assert_eq!(detected(""), []);
        assert_eq!(detected("\u{0}\u{1}garbage\n  I2C bus: x\n"), []);
    }

    #[test]
    fn a_display_missing_a_field_or_with_a_bad_bus_is_skipped() {
        let text = "Display 1\n   I2C bus:  /dev/i2c-x\n   DRM connector: card0-DP-3\n\
                    Display 2\n   DRM connector: card0-DP-4\n\
                    Display 3\n\tI2C bus:/dev/i2c-7\n\tDRM connector:DP-5   \n";
        assert_eq!(detected(text), [display("DP-5", 7)]);
    }

    #[test]
    fn the_brightness_reading_gives_level_and_max() {
        assert_eq!(
            reading(READ),
            Some(Reading {
                level: 50,
                max: 100
            })
        );
        assert_eq!(
            reading("noise\n  VCP   10 C 120 100  \n"),
            Some(Reading {
                level: 100,
                max: 100
            })
        );
    }

    #[test]
    fn a_reading_that_is_not_continuous_or_has_no_range_is_none() {
        for text in [
            "",
            "VCP 10 SNC x01",
            "VCP 10 C 5 0",
            "VCP 10 C five 100",
            "VCP 12 C 5 100",
            "VCP 10 ERR",
        ] {
            assert_eq!(reading(text), None, "{text:?}");
        }
    }
}
