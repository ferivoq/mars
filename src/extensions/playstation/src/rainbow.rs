use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use super::colour::Rgb;

pub(super) const STEP: Duration = Duration::from_millis(100);
const TURN: Duration = Duration::from_secs(12);
const FULL: f64 = 255.0;

#[must_use]
pub(super) fn now() -> Rgb {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    at(since.unwrap_or_default())
}

#[must_use]
fn at(since_epoch: Duration) -> Rgb {
    let turned = since_epoch.as_secs_f64() / TURN.as_secs_f64();
    let hue = turned.fract() * 6.0;
    Rgb([5.0, 3.0, 1.0].map(|offset| part(hue, offset)))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to a byte"
)]
fn part(hue: f64, offset: f64) -> u8 {
    let from_peak = (hue + offset) % 6.0;
    let missing = from_peak.min(4.0 - from_peak).clamp(0.0, 1.0);
    ((1.0 - missing) * FULL).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_goes_through_every_colour_and_starts_again() {
        let seen = [0, 2, 4, 6, 8, 10, 12].map(|second| at(Duration::from_secs(second)).0);
        let expected = [
            [255, 0, 0],
            [255, 255, 0],
            [0, 255, 0],
            [0, 255, 255],
            [0, 0, 255],
            [255, 0, 255],
            [255, 0, 0],
        ];
        assert_eq!(seen, expected);
    }
}
