use mars_ext_accessory::choices::Choice;
use serde::Deserialize;
use serde::Serialize;

const LIGHT_GAMMA: f64 = 2.2;
const FULL: f64 = 255.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rgb(pub [u8; 3]);

pub(super) const WHITE: Rgb = Rgb([0xff, 0xff, 0xff]);

impl Rgb {
    #[must_use]
    pub(super) fn from_hex(text: &str) -> Option<Rgb> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.is_ascii() {
            return None;
        }
        let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        Some(Rgb([part(0)?, part(2)?, part(4)?]))
    }

    #[must_use]
    pub(super) fn hex(self) -> String {
        let Rgb([red, green, blue]) = self;
        format!("#{red:02x}{green:02x}{blue:02x}")
    }

    #[must_use]
    pub(super) fn lit(self, brightness: f64) -> [u8; 3] {
        let strongest = self.0.into_iter().max().unwrap_or_default();
        self.0.map(|part| {
            let light = (f64::from(part) / FULL * brightness).powf(LIGHT_GAMMA) * FULL;
            let least = if part == strongest && part > 0 && brightness > 0.0 {
                1.0
            } else {
                0.0
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to a byte"
            )]
            let light = light.round().clamp(least, FULL) as u8;
            light
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Colour {
    Theme,
    White,
    Red,
    Amber,
    Green,
    Cyan,
    Blue,
    Purple,
    Rainbow,
}

pub(super) const COLOURS: &[Choice<Colour>] = &[
    Choice::new(Colour::Theme, "theme", "Theme colour"),
    Choice::new(Colour::White, "white", "White"),
    Choice::new(Colour::Red, "red", "Red"),
    Choice::new(Colour::Amber, "amber", "Amber"),
    Choice::new(Colour::Green, "green", "Green"),
    Choice::new(Colour::Cyan, "cyan", "Cyan"),
    Choice::new(Colour::Blue, "blue", "Blue"),
    Choice::new(Colour::Purple, "purple", "Purple"),
    Choice::new(Colour::Rainbow, "rainbow", "Rainbow"),
];

impl Colour {
    #[must_use]
    pub(super) fn rgb(self, given: Option<Rgb>) -> Rgb {
        match self {
            Colour::Theme | Colour::Rainbow => given.unwrap_or(WHITE),
            Colour::White => WHITE,
            Colour::Red => Rgb([0xff, 0x2b, 0x2b]),
            Colour::Amber => Rgb([0xff, 0xb0, 0x00]),
            Colour::Green => Rgb([0x22, 0xd2, 0x5a]),
            Colour::Cyan => Rgb([0x19, 0xc8, 0xe6]),
            Colour::Blue => Rgb([0x30, 0x60, 0xff]),
            Colour::Purple => Rgb([0xb4, 0x3c, 0xff]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_colour_is_read_from_its_hex_and_anything_else_is_not() {
        assert_eq!(Rgb::from_hex("#FF8A4C"), Some(Rgb([255, 138, 76])));
        assert_eq!(Rgb([255, 138, 76]).hex(), "#ff8a4c");
        for odd in ["", "#fff", "ff8a4c", "#ff8a4", "#gg8a4c", "#ééé"] {
            assert_eq!(Rgb::from_hex(odd), None, "{odd}");
        }
    }

    #[test]
    fn full_brightness_keeps_full_parts_and_lowers_middling_ones_for_the_light() {
        assert_eq!(WHITE.lit(1.0), [255, 255, 255]);
        let [red, green, blue] = Rgb([255, 138, 76]).lit(1.0);
        assert_eq!(red, 255);
        assert!(green < 90 && blue < green, "{green} {blue}");
    }

    #[test]
    fn a_dim_light_never_goes_out_and_only_no_brightness_is_off() {
        assert_eq!(Rgb([255, 43, 43]).lit(0.05), [1, 0, 0]);
        assert_eq!(WHITE.lit(0.0), [0, 0, 0]);
    }
}
