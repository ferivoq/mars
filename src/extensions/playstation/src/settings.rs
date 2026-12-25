use mars_ext_accessory::choices::Choice;
use serde::Deserialize;
use serde::Serialize;

use super::colour::Colour;

pub(super) const BRIGHTEST: u8 = 20;
pub(super) const STRONGEST: u8 = 7;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Player {
    Off,
    One,
    Two,
    Three,
    Four,
}

impl Player {
    #[must_use]
    pub(super) fn lights(self) -> u8 {
        match self {
            Player::Off => 0b00000,
            Player::One => 0b00100,
            Player::Two => 0b01010,
            Player::Three => 0b10101,
            Player::Four => 0b11011,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum PlayerBrightness {
    High,
    Medium,
    Low,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum TurnOff {
    Never,
    Minutes5,
    Minutes15,
    Minutes30,
}

impl TurnOff {
    #[must_use]
    pub(super) fn minutes(self) -> Option<u64> {
        match self {
            TurnOff::Never => None,
            TurnOff::Minutes5 => Some(5),
            TurnOff::Minutes15 => Some(15),
            TurnOff::Minutes30 => Some(30),
        }
    }
}

pub(super) const PLAYERS: &[Choice<Player>] = &[
    Choice::new(Player::Off, "off", "Off"),
    Choice::new(Player::One, "1", "Player 1"),
    Choice::new(Player::Two, "2", "Player 2"),
    Choice::new(Player::Three, "3", "Player 3"),
    Choice::new(Player::Four, "4", "Player 4"),
];

pub(super) const PLAYER_BRIGHTNESSES: &[Choice<PlayerBrightness>] = &[
    Choice::new(PlayerBrightness::Low, "low", "Low"),
    Choice::new(PlayerBrightness::Medium, "medium", "Medium"),
    Choice::new(PlayerBrightness::High, "high", "High"),
];

pub(super) const TURN_OFFS: &[Choice<TurnOff>] = &[
    Choice::new(TurnOff::Never, "never", "Never"),
    Choice::new(TurnOff::Minutes5, "5", "5 min"),
    Choice::new(TurnOff::Minutes15, "15", "15 min"),
    Choice::new(TurnOff::Minutes30, "30", "30 min"),
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(super) struct Settings {
    pub colour: Colour,
    pub brightness: u8,
    pub player: Player,
    pub player_brightness: PlayerBrightness,
    pub vibration: u8,
    pub turn_off: TurnOff,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            colour: Colour::Blue,
            brightness: 16,
            player: Player::One,
            player_brightness: PlayerBrightness::High,
            vibration: STRONGEST,
            turn_off: TurnOff::Minutes15,
        }
    }
}

impl Settings {
    #[must_use]
    pub(super) fn within_limits(self) -> Settings {
        Settings {
            brightness: self.brightness.min(BRIGHTEST),
            vibration: self.vibration.min(STRONGEST),
            ..self
        }
    }
}
