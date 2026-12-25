use serde_json::Value;
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub level: u8,
    pub charging: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Battery {
    pub single: Option<Cell>,
    pub left: Option<Cell>,
    pub right: Option<Cell>,
    pub case: Option<Cell>,
}

impl Battery {
    #[must_use]
    pub fn levels(self) -> Value {
        self.each(|cell| json!(cell.map(|cell| cell.level)))
    }

    #[must_use]
    pub fn charging(self) -> Value {
        self.each(|cell| json!(cell.is_some_and(|cell| cell.charging)))
    }

    fn each(self, shown: impl Fn(Option<Cell>) -> Value) -> Value {
        json!({
            "single": shown(self.single),
            "left": shown(self.left),
            "right": shown(self.right),
            "case": shown(self.case),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_shows_its_level_and_whether_it_charges_and_a_missing_part_shows_none() {
        let battery = Battery {
            left: Some(Cell {
                level: 80,
                charging: true,
            }),
            case: Some(Cell {
                level: 40,
                charging: false,
            }),
            ..Battery::default()
        };
        assert_eq!(
            battery.levels(),
            json!({"single": null, "left": 80, "right": null, "case": 40})
        );
        assert_eq!(
            battery.charging(),
            json!({"single": false, "left": true, "right": false, "case": false})
        );
    }
}
