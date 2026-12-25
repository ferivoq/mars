use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Setting {
    Paper,
    Sides,
    Colour,
}

const PAPERS: [(&str, &str); 10] = [
    ("A3", "A3"),
    ("A4", "A4"),
    ("A5", "A5"),
    ("A6", "A6"),
    ("B5", "B5"),
    ("Letter", "Letter"),
    ("Legal", "Legal"),
    ("Tabloid", "Tabloid"),
    ("4x6", "4 × 6 in"),
    ("5x7", "5 × 7 in"),
];

const SIDES: [(&str, &str); 3] = [
    ("None", "One side"),
    ("DuplexNoTumble", "Both sides"),
    ("DuplexTumble", "Both sides, short edge"),
];

const COLOURS: [&str; 5] = ["RGB", "CMYK", "CMY", "AdobeRGB", "Color"];
const BLACK_AND_WHITE: &str = "Gray";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Choice {
    option: &'static str,
    chosen: String,
    offered: Vec<(String, &'static str)>,
}

impl Choice {
    pub(super) fn argument(&self, value: &str) -> Option<String> {
        self.offered
            .iter()
            .any(|(offered, _)| offered == value)
            .then(|| format!("{}={value}", self.option))
    }

    pub(super) fn told(&self) -> Value {
        let offered: Vec<Value> = self
            .offered
            .iter()
            .map(|(value, label)| json!([label, value]))
            .collect();
        json!({ "chosen": self.chosen, "offered": offered })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Choices {
    paper: Option<Choice>,
    sides: Option<Choice>,
    colour: Option<Choice>,
}

impl Choices {
    pub(super) fn of(options_listed: &str) -> Choices {
        let mut choices = Choices::default();
        for line in options_listed.lines() {
            let Some((key, values)) = line.split_once(": ") else {
                continue;
            };
            let offered = Offered::of(values);
            match key.split('/').next() {
                Some("PageSize") => choices.paper = offered.named("PageSize", &PAPERS),
                Some("Duplex") => choices.sides = offered.named("Duplex", &SIDES),
                Some("ColorModel") => choices.colour = offered.colour(),
                _ => {}
            }
        }
        choices
    }

    pub(super) fn of_setting(&self, setting: Setting) -> Option<&Choice> {
        match setting {
            Setting::Paper => self.paper.as_ref(),
            Setting::Sides => self.sides.as_ref(),
            Setting::Colour => self.colour.as_ref(),
        }
    }
}

struct Offered<'a> {
    values: Vec<&'a str>,
    chosen: &'a str,
}

impl<'a> Offered<'a> {
    fn of(listed: &'a str) -> Offered<'a> {
        let mut offered = Offered {
            values: Vec::new(),
            chosen: "",
        };
        for word in listed.split_whitespace() {
            let value = word.strip_prefix('*').unwrap_or(word);
            if value != word {
                offered.chosen = value;
            }
            offered.values.push(value);
        }
        offered
    }

    fn named(&self, option: &'static str, names: &[(&str, &'static str)]) -> Option<Choice> {
        let offered: Vec<(String, &'static str)> = names
            .iter()
            .filter(|(value, _)| self.values.contains(value))
            .map(|&(value, label)| (value.to_string(), label))
            .collect();
        choice(option, self.chosen, offered)
    }

    fn colour(&self) -> Option<Choice> {
        let colour = COLOURS.iter().find(|name| self.values.contains(name))?;
        if !self.values.contains(&BLACK_AND_WHITE) {
            return None;
        }
        let chosen = if COLOURS.contains(&self.chosen) {
            colour
        } else {
            BLACK_AND_WHITE
        };
        let offered = vec![
            ((*colour).to_string(), "Colour"),
            (BLACK_AND_WHITE.to_string(), "Black and white"),
        ];
        choice("ColorModel", chosen, offered)
    }
}

fn choice(
    option: &'static str,
    chosen: &str,
    offered: Vec<(String, &'static str)>,
) -> Option<Choice> {
    (offered.len() > 1).then(|| Choice {
        option,
        chosen: chosen.to_string(),
        offered,
    })
}
