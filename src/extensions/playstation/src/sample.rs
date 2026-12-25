use super::look::Bus;

const USB_REPORT: u8 = 0x01;
const USB_COMMON: usize = 1;
const BLUETOOTH_REPORT: u8 = 0x31;
const BLUETOOTH_COMMON: usize = 2;
const COMMON_BYTES: usize = 55;

const BUTTONS: usize = 7;
const HAT_AT_REST: u8 = 0x08;
const SYSTEM_BUTTONS: u8 = 0b111;
const LEAN: usize = 21;
const TOUCHES: [usize; 2] = [32, 36];
const NOT_TOUCHED: u8 = 1 << 7;
const POWER: usize = 52;
const ON_BATTERY: u8 = 0;

const STICK_STIRS: u8 = 12;
const LEAN_STIRS: u16 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sample {
    levers: [u8; 6],
    lean: [i16; 3],
    pressed: bool,
    charging: bool,
}

impl Sample {
    #[must_use]
    pub(super) fn read(bus: Bus, report: &[u8]) -> Option<Sample> {
        let (number, starts) = match bus {
            Bus::Usb => (USB_REPORT, USB_COMMON),
            Bus::Bluetooth => (BLUETOOTH_REPORT, BLUETOOTH_COMMON),
        };
        if report.first() != Some(&number) {
            return None;
        }
        let common = report.get(starts..starts + COMMON_BYTES)?;
        let lean = |axis: usize| {
            let at = LEAN + 2 * axis;
            i16::from_le_bytes([common[at], common[at + 1]])
        };
        let buttons = &common[BUTTONS..BUTTONS + 3];
        let pressed = buttons[0] != HAT_AT_REST
            || buttons[1] != 0
            || buttons[2] & SYSTEM_BUTTONS != 0
            || TOUCHES
                .into_iter()
                .any(|touch| common[touch] & NOT_TOUCHED == 0);
        Some(Sample {
            levers: common[..6].try_into().ok()?,
            lean: [lean(0), lean(1), lean(2)],
            pressed,
            charging: common[POWER] >> 4 != ON_BATTERY,
        })
    }

    #[must_use]
    pub(super) fn is_in_use_since(self, before: Sample) -> bool {
        let levers = self.levers.into_iter().zip(before.levers);
        let lean = self.lean.into_iter().zip(before.lean);
        self.pressed
            || self.charging
            || levers
                .into_iter()
                .any(|(now, then)| now.abs_diff(then) > STICK_STIRS)
            || lean
                .into_iter()
                .any(|(now, then)| now.abs_diff(then) > LEAN_STIRS)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[must_use]
    pub(crate) fn resting() -> [u8; 78] {
        let mut report = [0; 78];
        report[0] = BLUETOOTH_REPORT;
        let common = &mut report[BLUETOOTH_COMMON..];
        common[..6].copy_from_slice(&[128, 125, 130, 128, 0, 0]);
        common[BUTTONS] = HAT_AT_REST;
        for (axis, lean) in [-38_i16, 8073, 1065].into_iter().enumerate() {
            common[LEAN + 2 * axis..][..2].copy_from_slice(&lean.to_le_bytes());
        }
        for touch in TOUCHES {
            common[touch] = NOT_TOUCHED;
        }
        report
    }

    fn sample(change: impl FnOnce(&mut [u8])) -> Sample {
        let mut report = resting();
        change(&mut report[BLUETOOTH_COMMON..]);
        Sample::read(Bus::Bluetooth, &report).unwrap()
    }

    #[test]
    fn a_controller_on_a_table_is_not_in_use_through_the_noise_measured_on_one() {
        let noise = sample(|common| {
            common[0] = 129;
            common[LEAN..LEAN + 2].copy_from_slice(&(-107_i16).to_le_bytes());
            common[LEAN + 2..LEAN + 4].copy_from_slice(&8353_i16.to_le_bytes());
        });
        assert!(!noise.is_in_use_since(sample(|_| {})));
    }

    #[test]
    fn a_button_a_stick_a_touch_a_lean_or_a_charger_is_use() {
        type Change = fn(&mut [u8]);
        let changes: [(&str, Change); 7] = [
            ("stick", |common| common[2] = 180),
            ("trigger", |common| common[5] = 90),
            ("d-pad", |common| common[BUTTONS] = 0),
            ("cross", |common| common[BUTTONS] = 0x28),
            ("PS", |common| common[BUTTONS + 2] = 1),
            ("touch", |common| common[TOUCHES[1]] = 5),
            ("charger", |common| common[POWER] = 0x15),
        ];
        for (name, change) in changes {
            assert!(sample(change).is_in_use_since(sample(|_| {})), "{name}");
        }
        let leaning = sample(|common| {
            common[LEAN + 4..LEAN + 6].copy_from_slice(&2000_i16.to_le_bytes());
        });
        assert!(leaning.is_in_use_since(sample(|_| {})));
    }

    #[test]
    fn a_report_of_another_kind_or_a_short_one_is_no_sample() {
        assert_eq!(Sample::read(Bus::Usb, &resting()), None);
        assert_eq!(Sample::read(Bus::Bluetooth, &resting()[..20]), None);
        assert_eq!(Sample::read(Bus::Bluetooth, &[]), None);
    }
}
