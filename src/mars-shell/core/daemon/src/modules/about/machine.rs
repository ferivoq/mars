use std::path::Path;

use crate::util::sysfs;

const DMI: &str = "sys/class/dmi/id";
const LAPTOP_CHASSIS: [&str; 8] = ["8", "9", "10", "11", "14", "30", "31", "32"];
const PLACEHOLDERS: [&str; 16] = [
    "to be filled by o.e.m.",
    "system product name",
    "system manufacturer",
    "system version",
    "default string",
    "not applicable",
    "not specified",
    "type1productconfigid",
    "o.e.m.",
    "oem",
    "none",
    "invalid",
    "unknown",
    "undefined",
    "0123456789",
    "x.x",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Machine {
    pub(super) name: String,
    pub(super) is_board: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Firmware {
    pub(super) version: String,
    pub(super) month: Option<String>,
}

#[must_use]
pub fn model(root: &Path) -> Option<String> {
    Machine::read(root).map(|machine| machine.name)
}

#[must_use]
pub fn is_laptop(root: &Path) -> bool {
    field(root, "chassis_type").is_some_and(|kind| LAPTOP_CHASSIS.contains(&kind.as_str()))
}

impl Machine {
    #[must_use]
    pub(super) fn read(root: &Path) -> Option<Machine> {
        let product = more_descriptive(field(root, "product_family"), field(root, "product_name"));
        let board = field(root, "board_name");
        if is_laptop(root) {
            return product.or(board).map(|name| Machine {
                name,
                is_board: false,
            });
        }
        match (product, board) {
            (Some(name), Some(board)) if is_named_by_product(&name, without_code(&board)) => {
                Some(Machine {
                    name,
                    is_board: false,
                })
            }
            (_, Some(board)) => Some(Machine {
                name: without_code(&board).to_string(),
                is_board: true,
            }),
            (Some(name), None) => Some(Machine {
                name,
                is_board: false,
            }),
            (None, None) => None,
        }
    }
}

impl Firmware {
    #[must_use]
    pub(super) fn read(root: &Path) -> Option<Firmware> {
        Some(Firmware {
            version: field(root, "bios_version")?,
            month: field(root, "bios_date").and_then(|date| month_of(&date)),
        })
    }
}

fn month_of(date: &str) -> Option<String> {
    let mut parts = date.split('/');
    let (month, day, year) = (parts.next()?, parts.next()?, parts.next()?);
    let number = |text: &str, digits: usize| {
        (text.len() == digits)
            .then(|| text.parse::<u16>().ok())
            .flatten()
    };
    let (month, _, year) = (number(month, 2)?, number(day, 2)?, number(year, 4)?);
    ((1..=12).contains(&month) && year > 1990).then(|| format!("{year}-{month:02}"))
}

fn field(root: &Path, name: &str) -> Option<String> {
    sysfs::text(&root.join(DMI).join(name)).filter(|value| !is_placeholder(value))
}

fn is_placeholder(value: &str) -> bool {
    let lowered = value.trim().to_lowercase();
    lowered.is_empty() || PLACEHOLDERS.contains(&lowered.as_str())
}

fn is_named_by_product(product: &str, board: &str) -> bool {
    is_code(board) || (!is_code(product) && product != board)
}

fn is_code(name: &str) -> bool {
    word_count(name) == 1 && name.bytes().any(|byte| byte.is_ascii_digit())
}

fn without_code(board: &str) -> &str {
    board
        .strip_suffix(')')
        .and_then(|board| board.rsplit_once(" ("))
        .filter(|(name, code)| !name.is_empty() && is_code(code))
        .map_or(board, |(name, _)| name)
}

fn more_descriptive(family: Option<String>, model: Option<String>) -> Option<String> {
    match (family, model) {
        (Some(family), Some(model)) if word_count(&family) > word_count(&model) => Some(family),
        (family, model) => model.or(family),
    }
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

#[cfg(test)]
mod tests;
