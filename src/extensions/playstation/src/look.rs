use super::colour::Rgb;
use super::roll::Motors;
use super::settings::BRIGHTEST;
use super::settings::PlayerBrightness;
use super::settings::STRONGEST;
use super::settings::Settings;

const COMMON_BYTES: usize = 47;
const USB_REPORT: u8 = 0x02;
const USB_BYTES: usize = 63;
const BLUETOOTH_REPORT: u8 = 0x31;
const BLUETOOTH_TAG: u8 = 0x10;
const BLUETOOTH_COMMON: usize = 3;
const BLUETOOTH_SUMMED: usize = 74;
const BLUETOOTH_BYTES: usize = 78;
const OUTPUT_SEED: u8 = 0xa2;
const CRC32: u32 = 0xedb8_8320;

const MOTORS_TAKEN: usize = 0;
const MOTORS_FOLLOW_REPORTS: u8 = 1 << 1;
const CHANGES: usize = 1;
const LIGHT_BAR: u8 = 1 << 2;
const PLAYER_LIGHTS: u8 = 1 << 4;
const MOTOR_POWER: u8 = 1 << 6;
const RIGHT_MOTOR: usize = 2;
const LEFT_MOTOR: usize = 3;
const POWER_CUT: usize = 36;
const MORE_CHANGES: usize = 38;
const PLAYER_LIGHT_BRIGHTNESS: u8 = 1;
const MOTOR_LEVELS: u8 = 1 << 2;
const PLAYER_BRIGHTNESS: usize = 42;
const PLAYERS: usize = 43;
const COLOUR: usize = 44;

const ALLOWED: [(usize, u8); 9] = [
    (MOTORS_TAKEN, MOTORS_FOLLOW_REPORTS),
    (CHANGES, LIGHT_BAR | PLAYER_LIGHTS | MOTOR_POWER),
    (POWER_CUT, STRONGEST),
    (MORE_CHANGES, PLAYER_LIGHT_BRIGHTNESS),
    (PLAYER_BRIGHTNESS, 0b11),
    (PLAYERS, 0b1_1111),
    (COLOUR, 0xff),
    (COLOUR + 1, 0xff),
    (COLOUR + 2, 0xff),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bus {
    Usb,
    Bluetooth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Look(pub(super) [u8; COMMON_BYTES]);

impl Look {
    #[must_use]
    pub(super) fn of(settings: Settings, given: Option<Rgb>) -> Look {
        let settings = settings.within_limits();
        let brightness = f64::from(settings.brightness) / f64::from(BRIGHTEST);
        let mut common = [0; COMMON_BYTES];
        common[MOTORS_TAKEN] = MOTORS_FOLLOW_REPORTS;
        common[CHANGES] = LIGHT_BAR | PLAYER_LIGHTS | MOTOR_POWER;
        common[POWER_CUT] = STRONGEST - settings.vibration;
        common[MORE_CHANGES] = PLAYER_LIGHT_BRIGHTNESS;
        common[PLAYER_BRIGHTNESS] = match settings.player_brightness {
            PlayerBrightness::High => 0,
            PlayerBrightness::Medium => 1,
            PlayerBrightness::Low => 2,
        };
        common[PLAYERS] = settings.player.lights();
        let lit = settings.colour.rgb(given).lit(brightness);
        common[COLOUR..].copy_from_slice(&lit);
        Look(common)
    }

    #[must_use]
    pub(super) fn is_only_lights_and_strength(&self) -> bool {
        self.0.iter().enumerate().all(|(at, byte)| {
            let allowed = ALLOWED.iter().find(|(allowed, _)| *allowed == at);
            byte & !allowed.map_or(0, |(_, bits)| *bits) == 0
        })
    }

    #[must_use]
    pub(super) fn framed(&self, bus: Bus, sequence: u8) -> Vec<u8> {
        framed(&self.0, bus, sequence)
    }
}

#[must_use]
pub(super) fn running(motors: Motors, bus: Bus, sequence: u8) -> Vec<u8> {
    let mut common = [0; COMMON_BYTES];
    common[MOTORS_TAKEN] = MOTORS_FOLLOW_REPORTS;
    common[RIGHT_MOTOR] = motors.right;
    common[LEFT_MOTOR] = motors.left;
    common[MORE_CHANGES] = MOTOR_LEVELS;
    framed(&common, bus, sequence)
}

fn framed(common: &[u8; COMMON_BYTES], bus: Bus, sequence: u8) -> Vec<u8> {
    match bus {
        Bus::Usb => {
            let mut frame = vec![0; USB_BYTES];
            frame[0] = USB_REPORT;
            frame[1..=COMMON_BYTES].copy_from_slice(common);
            frame
        }
        Bus::Bluetooth => {
            let mut frame = vec![0; BLUETOOTH_SUMMED];
            frame[0] = BLUETOOTH_REPORT;
            frame[1] = sequence << 4;
            frame[2] = BLUETOOTH_TAG;
            frame[BLUETOOTH_COMMON..BLUETOOTH_COMMON + COMMON_BYTES].copy_from_slice(common);
            let sum = crc32(&frame);
            frame.reserve_exact(BLUETOOTH_BYTES - BLUETOOTH_SUMMED);
            frame.extend(sum.to_le_bytes());
            frame
        }
    }
}

fn crc32(frame: &[u8]) -> u32 {
    let seeded = [OUTPUT_SEED].into_iter().chain(frame.iter().copied());
    let sum = seeded.fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| {
            (sum >> 1) ^ (CRC32 & (sum & 1).wrapping_neg())
        })
    });
    !sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::Colour;
    use crate::settings::Player;

    fn red() -> Settings {
        Settings {
            colour: Colour::Red,
            brightness: BRIGHTEST,
            player: Player::Four,
            player_brightness: PlayerBrightness::Low,
            vibration: 0,
            ..Settings::default()
        }
    }

    #[test]
    fn a_look_sets_the_bytes_proven_on_a_real_controller_and_no_other() {
        let Look(common) = Look::of(red(), None);
        let mut expected = [0; COMMON_BYTES];
        expected[0] = 0x02;
        expected[1] = 0x54;
        expected[36] = 0x07;
        expected[38] = 1;
        expected[42] = 2;
        expected[43] = 0b11011;
        expected[44] = 255;
        expected[45] = 5;
        expected[46] = 5;
        assert_eq!(common, expected);
    }

    #[test]
    fn full_vibration_takes_nothing_off_the_motors() {
        let full = Settings {
            vibration: STRONGEST,
            ..red()
        };
        assert_eq!(Look::of(full, None).0[36], 0);
    }

    #[test]
    fn a_look_leaves_a_games_vibration_running() {
        let Look(common) = Look::of(red(), None);
        assert_eq!(common[MOTORS_TAKEN], MOTORS_FOLLOW_REPORTS);
        assert_eq!(common[MORE_CHANGES] & MOTOR_LEVELS, 0);
        assert_eq!((common[RIGHT_MOTOR], common[LEFT_MOTOR]), (0, 0));
    }

    #[test]
    fn a_byte_that_is_not_lights_or_strength_is_noticed_wherever_it_is() {
        let look = Look::of(red(), None);
        assert!(look.is_only_lights_and_strength());
        for at in 0..COMMON_BYTES {
            let mut odd = look;
            odd.0[at] = 0xff;
            let whole_byte = (COLOUR..COLOUR + 3).contains(&at);
            assert_eq!(odd.is_only_lights_and_strength(), whole_byte, "byte {at}");
        }
    }

    #[test]
    fn the_motors_are_run_and_stopped_without_touching_the_lights_or_strength() {
        for (left, right) in [(200, 100), (0, 0)] {
            let frame = running(Motors { left, right }, Bus::Usb, 0);
            let mut expected = [0; USB_BYTES];
            expected[0] = 0x02;
            expected[1] = 0x02;
            expected[3] = right;
            expected[4] = left;
            expected[39] = 0x04;
            assert_eq!(frame, expected);
        }
    }

    #[test]
    fn over_usb_the_look_follows_the_report_number() {
        let frame = Look::of(red(), None).framed(Bus::Usb, 3);
        assert_eq!(frame.len(), 63);
        assert_eq!((frame[0], frame[2], frame[45]), (0x02, 0x54, 255));
    }

    #[test]
    fn over_bluetooth_the_frame_is_counted_and_summed() {
        let frame = Look::of(red(), None).framed(Bus::Bluetooth, 3);
        assert_eq!(frame.len(), 78);
        assert_eq!(frame[..3], [0x31, 0x30, 0x10]);
        assert_eq!((frame[4], frame[47]), (0x54, 255));
        assert_eq!(frame[74..], crc32(&frame[..74]).to_le_bytes());
    }

    #[test]
    fn the_sum_is_the_usual_crc32_over_the_seed_and_the_frame() {
        assert_eq!(crc32(b"123456789"), PYTHONS_ZLIB_OVER_A2_AND_DIGITS);
    }

    const PYTHONS_ZLIB_OVER_A2_AND_DIGITS: u32 = 0x63da_9f12;
}
