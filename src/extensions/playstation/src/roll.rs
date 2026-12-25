use std::time::Duration;

pub(super) const LASTS: Duration = Duration::from_millis(650);
pub(super) const STEP: Duration = Duration::from_millis(15);

const LEFT_PEAKS_AT: f64 = 0.18;
const RIGHT_PEAKS_AT: f64 = 0.42;
const WIDTH: f64 = 0.14;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Motors {
    pub left: u8,
    pub right: u8,
}

#[must_use]
pub(super) fn at(elapsed: Duration) -> Motors {
    if elapsed >= LASTS {
        return Motors::default();
    }
    Motors {
        left: swell(elapsed, LEFT_PEAKS_AT),
        right: swell(elapsed, RIGHT_PEAKS_AT),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a swell is between 0 and 1"
)]
fn swell(elapsed: Duration, peaks_at: f64) -> u8 {
    let away = (elapsed.as_secs_f64() - peaks_at) / WIDTH;
    ((-away * away).exp() * f64::from(u8::MAX)).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_moves_from_the_left_hand_to_the_right_and_ends_still() {
        let early = at(Duration::from_millis(180));
        let late = at(Duration::from_millis(420));
        assert_eq!((early.left, late.right), (255, 255));
        assert!(early.right < 20 && late.left < 20);
        assert_eq!(at(LASTS), Motors::default());
    }
}
