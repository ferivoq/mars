use mars_ext_accessory::choices::Choice;

use super::frame::Id;
use super::ids;

const OFF: u8 = 0xff;
const TAP_ACTIONS: &[Choice<u8>] = &[
    Choice::new(1, "play_pause", "Play or pause"),
    Choice::new(2, "next", "Next track"),
    Choice::new(7, "previous", "Previous track"),
    Choice::new(0, "assistant", "Voice assistant"),
    Choice::new(OFF, "off", "Off"),
];
const LONG_TAP_ACTIONS: &[Choice<u8>] = &[
    Choice::new(10, "noise", "Noise control"),
    Choice::new(0, "assistant", "Voice assistant"),
    Choice::new(18, "volume_up", "Volume up"),
    Choice::new(19, "volume_down", "Volume down"),
    Choice::new(OFF, "off", "Off"),
];
const NOISE_CYCLES: &[Choice<u8>] = &[
    Choice::new(2, "off_anc_awareness", "Off, noise canceling and awareness"),
    Choice::new(1, "off_anc", "Off and noise canceling"),
    Choice::new(3, "anc_awareness", "Noise canceling and awareness"),
    Choice::new(4, "off_awareness", "Off and awareness"),
];
const SWIPE_ACTIONS: &[Choice<u8>] = &[
    Choice::new(0, "volume", "Volume"),
    Choice::new(OFF, "off", "Off"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gesture {
    DoubleTap,
    TripleTap,
    LongTap,
    NoiseCycle,
    Swipe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sides {
    LeftOnly,
    LeftAndRight,
    BothAsOne,
}

impl Sides {
    #[must_use]
    pub(super) fn each(self) -> &'static [Side] {
        match self {
            Sides::LeftOnly => &[Side::Left],
            Sides::LeftAndRight => &[Side::Left, Side::Right],
            Sides::BothAsOne => &[Side::Both],
        }
    }

    #[must_use]
    pub(super) fn heading(self, side: Side) -> &'static str {
        match (self, side) {
            (Sides::LeftAndRight, Side::Left) => "Left earbud",
            (Sides::LeftAndRight, Side::Right) => "Right earbud",
            _ => "",
        }
    }
}

impl Gesture {
    pub(super) const ALL: [Gesture; 5] = [
        Gesture::DoubleTap,
        Gesture::TripleTap,
        Gesture::LongTap,
        Gesture::NoiseCycle,
        Gesture::Swipe,
    ];

    #[must_use]
    pub(super) fn key(self) -> &'static str {
        match self {
            Gesture::DoubleTap => "double_tap",
            Gesture::TripleTap => "triple_tap",
            Gesture::LongTap => "long_tap",
            Gesture::NoiseCycle => "noise_cycle",
            Gesture::Swipe => "swipe",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Gesture::DoubleTap => "Double tap",
            Gesture::TripleTap => "Triple tap",
            Gesture::LongTap => "Press and hold",
            Gesture::NoiseCycle => "Press and hold switches between",
            Gesture::Swipe => "Swipe",
        }
    }

    #[must_use]
    pub(super) fn actions(self) -> &'static [Choice<u8>] {
        match self {
            Gesture::DoubleTap | Gesture::TripleTap => TAP_ACTIONS,
            Gesture::LongTap => LONG_TAP_ACTIONS,
            Gesture::NoiseCycle => NOISE_CYCLES,
            Gesture::Swipe => SWIPE_ACTIONS,
        }
    }

    #[must_use]
    pub(super) fn read_id(self) -> Id {
        match self {
            Gesture::DoubleTap => ids::DOUBLE_TAP_READ,
            Gesture::TripleTap => ids::TRIPLE_TAP_READ,
            Gesture::LongTap => ids::LONG_TAP_READ,
            Gesture::NoiseCycle => ids::NOISE_CYCLE_READ,
            Gesture::Swipe => ids::SWIPE_READ,
        }
    }

    #[must_use]
    pub(super) fn write_id(self) -> Id {
        match self {
            Gesture::DoubleTap => ids::DOUBLE_TAP_WRITE,
            Gesture::TripleTap => ids::TRIPLE_TAP_WRITE,
            Gesture::LongTap => ids::LONG_TAP_WRITE,
            Gesture::NoiseCycle => ids::NOISE_CYCLE_WRITE,
            Gesture::Swipe => ids::SWIPE_WRITE,
        }
    }
}
