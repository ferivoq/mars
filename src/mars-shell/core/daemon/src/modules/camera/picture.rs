use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::knob::{KNOB_COUNT, Knob};

const OLD_EXPOSURE_KEY: &str = "exposure";
const BRIGHTNESS_PER_EXPOSURE_STEP: i64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Picture {
    values: [i64; KNOB_COUNT],
}

impl Default for Picture {
    fn default() -> Picture {
        let mut values = [0; KNOB_COUNT];
        for knob in Knob::ALL {
            values[knob.index()] = knob.range().neutral;
        }
        Picture { values }
    }
}

impl Picture {
    #[must_use]
    pub(super) fn from_numbers(numbers: &BTreeMap<String, i64>) -> Picture {
        let mut picture = Picture::default();
        for (key, &value) in numbers {
            if let Some(knob) = Knob::named(key) {
                picture.set(knob, value);
            }
        }
        picture
    }

    #[must_use]
    pub(super) fn with_old_exposure(mut self, numbers: &BTreeMap<String, i64>) -> Picture {
        if let Some(steps) = numbers.get(OLD_EXPOSURE_KEY) {
            let lighter = steps.saturating_mul(BRIGHTNESS_PER_EXPOSURE_STEP);
            let brightness = self.value(Knob::Brightness).saturating_add(lighter);
            self.set(Knob::Brightness, brightness);
        }
        self
    }

    #[must_use]
    pub(super) fn with(changes: &[(Knob, i64)]) -> Picture {
        let mut picture = Picture::default();
        for &(knob, value) in changes {
            picture.set(knob, value);
        }
        picture
    }

    #[must_use]
    pub(super) fn value(&self, knob: Knob) -> i64 {
        self.values[knob.index()]
    }

    pub(super) fn set(&mut self, knob: Knob, value: i64) {
        self.values[knob.index()] = knob.clamped(value);
    }

    #[must_use]
    pub(super) fn values(&self) -> Vec<(String, i64)> {
        Knob::ALL
            .into_iter()
            .map(|knob| (knob.key().to_string(), self.value(knob)))
            .collect()
    }

    #[must_use]
    pub(super) fn values_json(&self) -> Value {
        let values: Map<String, Value> = self
            .values()
            .into_iter()
            .map(|(key, value)| (key, Value::from(value)))
            .collect();
        Value::Object(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_exposure_reads_as_brightness() {
        let read = |numbers: &[(&str, i64)]| {
            let numbers = numbers
                .iter()
                .map(|(key, value)| ((*key).to_string(), *value))
                .collect();
            Picture::from_numbers(&numbers)
                .with_old_exposure(&numbers)
                .value(Knob::Brightness)
        };
        assert_eq!(read(&[("exposure", 2), ("brightness", 5)]), 25);
        assert_eq!(read(&[("exposure", -3), ("brightness", -40)]), -50);
        assert_eq!(read(&[("exposure", 0)]), 0);
    }
}
