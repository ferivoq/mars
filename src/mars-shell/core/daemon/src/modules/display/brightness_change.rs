use serde_json::Value;

use super::backlight::Direction;
use super::backlight::Step;
use super::backlight::floor_of;
use crate::mailbox::CmdError;
use crate::util::py;

const PERCENT: f64 = 100.0;

#[derive(Clone, Copy, Debug)]
pub(super) enum BrightnessChange {
    Set(f64),
    Step(Step),
}

impl BrightnessChange {
    pub(super) fn asked(args: &Value) -> Result<BrightnessChange, CmdError> {
        if let Some(share) = args.get("set").and_then(Value::as_f64) {
            return Ok(BrightnessChange::Set(share));
        }
        args.get("step")
            .and_then(Value::as_str)
            .and_then(Step::parse)
            .map(BrightnessChange::Step)
            .ok_or_else(|| {
                CmdError::bad_request(
                    "set: a share of full brightness, or step: up, down, +N or -N".into(),
                )
            })
    }

    #[must_use]
    pub(super) fn level_after(self, level: i64, max: i64) -> i64 {
        let floor = floor_of(max);
        match self {
            BrightnessChange::Set(share) => {
                py::round(share.clamp(0.0, 1.0) * max as f64).max(floor)
            }
            BrightnessChange::Step(step) => {
                let by = py::round(max as f64 * step.percent as f64 / PERCENT);
                match step.direction {
                    Direction::Up => (level + by).min(max),
                    Direction::Down => (level - by).max(floor).min(level),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(arg: &str) -> BrightnessChange {
        BrightnessChange::Step(Step::parse(arg).unwrap())
    }

    #[test]
    fn a_set_is_a_share_of_max_never_under_the_floor() {
        assert_eq!(BrightnessChange::Set(0.73).level_after(50, 100), 73);
        assert_eq!(BrightnessChange::Set(0.0).level_after(50, 100), 1);
        assert_eq!(BrightnessChange::Set(2.0).level_after(50, 100), 100);
    }

    #[test]
    fn a_step_stops_at_the_top_and_the_floor() {
        assert_eq!(step("up").level_after(50, 100), 55);
        assert_eq!(step("up").level_after(98, 100), 100);
        assert_eq!(step("-10").level_after(5, 100), 1);
        assert_eq!(step("down").level_after(0, 100), 0);
    }
}
