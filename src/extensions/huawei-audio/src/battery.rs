use mars_ext_accessory::Battery as Shown;
use mars_ext_accessory::Cell;

use super::frame::Frame;

const OVERALL: u8 = 1;
const EACH_PART: u8 = 2;
const CHARGING: u8 = 3;
const FULL_PERCENT: u8 = 100;
const NOT_CHARGING: u8 = 0;
const IS_CHARGING: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Charging {
    pub left: Option<bool>,
    pub right: Option<bool>,
    pub case: Option<bool>,
    pub single: Option<bool>,
}

impl Charging {
    fn of_each_part(flags: &[u8]) -> Charging {
        let &[left, right, case] = flags else {
            return Charging::default();
        };
        Charging {
            left: flag(left),
            right: flag(right),
            case: flag(case),
            single: None,
        }
    }

    fn of_the_one_battery(flags: &[u8]) -> Charging {
        let known: Option<Vec<bool>> = flags.iter().copied().map(flag).collect();
        let known = known.filter(|flags| !flags.is_empty());
        Charging {
            single: known.map(|flags| flags.contains(&true)),
            ..Charging::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Battery {
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
    pub single: Option<u8>,
    pub charging: Charging,
}

impl Battery {
    #[must_use]
    pub(super) fn in_frame(frame: &Frame, single_battery: bool) -> Option<Battery> {
        let flags = frame.value(CHARGING).unwrap_or_default();
        let each_part = frame.value(EACH_PART).filter(|_| !single_battery);
        if let Some(&[left, right, case]) = each_part {
            return Some(Battery {
                left: reported(left),
                right: reported(right),
                case: reported(case),
                single: None,
                charging: Charging::of_each_part(flags),
            });
        }
        let overall = frame.byte(OVERALL)?;
        Some(Battery {
            single: reported(overall),
            charging: Charging::of_the_one_battery(flags),
            ..Battery::default()
        })
    }

    #[must_use]
    pub(super) fn shown(self) -> Shown {
        let charging = self.charging;
        Shown {
            single: cell(self.single, charging.single),
            left: cell(self.left, charging.left),
            right: cell(self.right, charging.right),
            case: cell(self.case, charging.case),
        }
    }
}

fn cell(level: Option<u8>, charging: Option<bool>) -> Option<Cell> {
    Some(Cell {
        level: level?,
        charging: charging == Some(true),
    })
}

fn reported(percent: u8) -> Option<u8> {
    (1..=FULL_PERCENT).contains(&percent).then_some(percent)
}

fn flag(byte: u8) -> Option<bool> {
    match byte {
        NOT_CHARGING => Some(false),
        IS_CHARGING => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
