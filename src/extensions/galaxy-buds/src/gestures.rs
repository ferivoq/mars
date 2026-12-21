const PINCH_AND_HOLD: u8 = 0x01;
const TRIPLE_PINCH: u8 = 0x02;
const DOUBLE_PINCH: u8 = 0x04;
const PINCH: u8 = 0x08;
const ANSWER_CALLS: u8 = 0x10;
const DECLINE_CALLS: u8 = 0x20;
const SWIPE: u8 = 0x40;
const TOUCH_CONTROLS: u8 = 0x80;
const IN_SET_ORDER: [u8; 8] = [
    TOUCH_CONTROLS,
    PINCH,
    DOUBLE_PINCH,
    TRIPLE_PINCH,
    PINCH_AND_HOLD,
    ANSWER_CALLS,
    DECLINE_CALLS,
    SWIPE,
];
const AFTER_THE_GESTURES: [u8; 2] = [1, 1];
const ON: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gesture {
    Media,
    AnswerCalls,
    DeclineCalls,
}

impl Gesture {
    fn bits(self) -> u8 {
        match self {
            Gesture::Media => PINCH | DOUBLE_PINCH | TRIPLE_PINCH | SWIPE,
            Gesture::AnswerCalls => ANSWER_CALLS,
            Gesture::DeclineCalls => DECLINE_CALLS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Gestures(u8);

impl Gestures {
    #[must_use]
    pub(super) fn in_status(byte: u8) -> Gestures {
        Gestures(byte)
    }

    #[must_use]
    pub(super) fn has(self, gesture: Gesture) -> bool {
        self.0 & gesture.bits() != 0
    }

    #[must_use]
    pub(super) fn with(self, gesture: Gesture, on: bool) -> Gestures {
        Gestures(if on {
            self.0 | gesture.bits()
        } else {
            self.0 & !gesture.bits()
        })
    }

    #[must_use]
    pub(super) fn as_set(self) -> Vec<u8> {
        let each = IN_SET_ORDER.iter().map(|bit| u8::from(self.0 & bit != 0));
        each.chain(AFTER_THE_GESTURES).collect()
    }

    #[must_use]
    pub(super) fn acknowledged(values: &[u8]) -> Option<Gestures> {
        let each = values.first_chunk::<{ IN_SET_ORDER.len() }>()?;
        let on = IN_SET_ORDER
            .iter()
            .zip(each)
            .filter(|(_, value)| **value == ON);
        Some(Gestures(on.fold(0, |bits, (bit, _)| bits | bit)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_GESTURE: u8 = 0xff;

    #[test]
    fn a_set_carries_each_bit_of_the_status_byte_as_a_byte_of_its_own_then_two_ones() {
        assert_eq!(
            Gestures::in_status(EVERY_GESTURE).as_set(),
            [1, 1, 1, 1, 1, 1, 1, 1, 1, 1]
        );
        assert_eq!(
            Gestures::in_status(0).as_set(),
            [0, 0, 0, 0, 0, 0, 0, 0, 1, 1]
        );
        assert_eq!(
            Gestures::in_status(TOUCH_CONTROLS | PINCH_AND_HOLD | DECLINE_CALLS).as_set(),
            [1, 0, 0, 0, 1, 0, 1, 0, 1, 1]
        );
        assert_eq!(
            Gestures::in_status(PINCH | DOUBLE_PINCH | TRIPLE_PINCH | SWIPE).as_set(),
            [0, 1, 1, 1, 0, 0, 0, 1, 1, 1]
        );
    }

    #[test]
    fn media_controls_are_on_while_any_of_their_four_gestures_is_and_change_all_four() {
        let only_swipe = Gestures::in_status(SWIPE | ANSWER_CALLS);
        assert!(only_swipe.has(Gesture::Media));
        assert!(only_swipe.has(Gesture::AnswerCalls));
        assert!(!only_swipe.has(Gesture::DeclineCalls));
        assert_eq!(
            only_swipe.with(Gesture::Media, true),
            Gestures::in_status(PINCH | DOUBLE_PINCH | TRIPLE_PINCH | SWIPE | ANSWER_CALLS)
        );
        assert_eq!(
            only_swipe.with(Gesture::Media, false),
            Gestures::in_status(ANSWER_CALLS)
        );
    }

    #[test]
    fn changing_one_gesture_keeps_the_bits_no_switch_stands_for() {
        let held = Gestures::in_status(EVERY_GESTURE);
        let without_decline = held.with(Gesture::DeclineCalls, false);
        assert_eq!(without_decline.as_set(), [1, 1, 1, 1, 1, 1, 0, 1, 1, 1]);
        let without_media = without_decline.with(Gesture::Media, false);
        assert_eq!(without_media.as_set(), [1, 0, 0, 0, 1, 1, 0, 0, 1, 1]);
    }

    #[test]
    fn an_acknowledgement_gives_the_gestures_back_in_the_order_they_are_set() {
        let held = Gestures::in_status(TOUCH_CONTROLS | PINCH | SWIPE | ANSWER_CALLS);
        assert_eq!(Gestures::acknowledged(&held.as_set()), Some(held));
        assert_eq!(Gestures::acknowledged(&held.as_set()[..8]), Some(held));
        assert_eq!(Gestures::acknowledged(&held.as_set()[..7]), None);
        assert_eq!(Gestures::acknowledged(&[]), None);
    }
}
