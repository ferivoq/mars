use super::wave::{Levels, QUIET_LIFT};

const BASS_SHARE: f64 = 0.75;
const QUICK_SECS: f64 = 0.018;
const SLOW_SECS: f64 = 0.22;
const USUAL_SECS: f64 = 1.2;
const SPREAD_ABOVE_USUAL: f64 = 1.1;
const SMALLEST_RISE: f64 = 0.06;
const APART_SECS: f64 = 0.24;
const WEAKEST: f64 = 0.45;
const STRENGTH_PER_RISE: f64 = 1.5;
const FIRST_SPREAD: f64 = 0.05;

pub(super) struct Beats {
    quick: f64,
    slow: f64,
    usual_rise: f64,
    spread: f64,
    at: f64,
    last_beat_at: f64,
    rising: bool,
}

impl Default for Beats {
    fn default() -> Beats {
        Beats {
            quick: 0.0,
            slow: 0.0,
            usual_rise: 0.0,
            spread: FIRST_SPREAD,
            at: 0.0,
            last_beat_at: f64::NEG_INFINITY,
            rising: false,
        }
    }
}

fn eased(held: f64, toward: f64, gap: f64, secs: f64) -> f64 {
    held + (toward - held) * (1.0 - (-gap / secs).exp())
}

fn bass_of(levels: &Levels) -> f64 {
    let loudness = |band: f64| band.powf(QUIET_LIFT.recip());
    loudness(levels[0]) * BASS_SHARE + loudness(levels[1]) * (1.0 - BASS_SHARE)
}

impl Beats {
    pub(super) fn heard(&mut self, levels: &Levels, frame_secs: f64) -> Option<f64> {
        let gap = frame_secs;
        self.at += gap;
        let at = self.at;
        let bass = bass_of(levels);
        self.quick = eased(self.quick, bass, gap, QUICK_SECS);
        self.slow = eased(self.slow, bass, gap, SLOW_SECS);
        let rise = (self.quick - self.slow).max(0.0);
        let needed = SMALLEST_RISE.max(self.usual_rise + SPREAD_ABOVE_USUAL * self.spread);
        let above = rise > needed;
        let beat = above && !self.rising && at - self.last_beat_at > APART_SECS;
        self.rising = above;
        self.usual_rise = eased(self.usual_rise, rise, gap, USUAL_SECS);
        self.spread = eased(self.spread, (rise - self.usual_rise).abs(), gap, USUAL_SECS);
        if !beat {
            return None;
        }
        self.last_beat_at = at;
        Some((WEAKEST + rise * STRENGTH_PER_RISE).min(1.0))
    }

    pub(super) fn forget(&mut self) {
        *self = Beats::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES_PER_SECOND: u32 = 60;
    const FRAME_SECS: f64 = 1.0 / 60.0;

    fn kick_drum(at: f64, beats_per_second: f64) -> Levels {
        let since_kick = (at * beats_per_second).fract() / beats_per_second;
        let kick = (-since_kick * 12.0).exp();
        [
            kick.powf(QUIET_LIFT),
            (0.3 * kick).powf(QUIET_LIFT),
            0.3,
            0.2,
            0.1,
        ]
    }

    fn beats_heard(seconds: u32, levels_at: impl Fn(f64) -> Levels) -> Vec<f64> {
        let mut beats = Beats::default();
        (0..seconds * FRAMES_PER_SECOND)
            .map(|frame| f64::from(frame) * FRAME_SECS)
            .filter(|&at| beats.heard(&levels_at(at), FRAME_SECS).is_some())
            .collect()
    }

    #[test]
    fn each_kick_is_one_beat() {
        let heard = beats_heard(8, |at| kick_drum(at, 2.0));
        assert!((15..=17).contains(&heard.len()), "{heard:?}");
        for pair in heard.windows(2) {
            assert!((pair[1] - pair[0] - 0.5).abs() < 0.05, "{heard:?}");
        }
    }

    #[test]
    fn a_steady_sound_has_no_beats() {
        assert!(beats_heard(6, |_| [0.8, 0.6, 0.5, 0.4, 0.3]).len() <= 1);
    }

    #[test]
    fn silence_has_no_beats() {
        assert!(beats_heard(4, |_| [0.0; 5]).is_empty());
    }

    #[test]
    fn beats_are_never_closer_than_their_gap() {
        let heard = beats_heard(4, |at| kick_drum(at, 8.0));
        for pair in heard.windows(2) {
            assert!(pair[1] - pair[0] > APART_SECS, "{heard:?}");
        }
    }

    #[test]
    fn a_beat_is_at_most_full_strength() {
        let mut beats = Beats::default();
        let strengths: Vec<f64> = (0..4 * FRAMES_PER_SECOND)
            .filter_map(|frame| {
                let at = f64::from(frame) * FRAME_SECS;
                beats.heard(&kick_drum(at, 2.0), FRAME_SECS)
            })
            .collect();
        assert!(
            strengths.iter().all(|s| (WEAKEST..=1.0).contains(s)),
            "{strengths:?}"
        );
    }
}
