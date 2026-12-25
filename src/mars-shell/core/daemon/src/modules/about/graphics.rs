use std::fs;
use std::path::Path;

use crate::util::pci::{self, PciId};
use crate::util::sysfs;

const AMD_NAMES: &str = "usr/share/libdrm/amdgpu.ids";
const INTEL_BUILT_IN_SLOT: &str = "0000:00:02.0";
const HWMON: &str = "hwmon";
const APU_ONLY_SENSOR: &str = "in1_input";
const HEX_PREFIX: &str = "0x";
const INTEL_FAMILIES: [&str; 5] = [
    "UHD Graphics",
    "HD Graphics",
    "Iris",
    "Arc ",
    "Integrated Graphics",
];
const ENDINGS: [&str; 9] = [
    " Max-Q / Mobile",
    " Mobile / Max-Q",
    " Max-Q",
    " Mobile",
    " GPU",
    " Controller",
    " (primary)",
    " (secondary)",
    " Series",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Maker {
    Intel,
    Amd,
    Nvidia,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Graphics {
    pub(super) name: String,
    pub(super) maker: Option<&'static str>,
    pub(super) built_in: bool,
}

impl Maker {
    fn of(id: PciId) -> Maker {
        match id.vendor {
            0x8086 => Maker::Intel,
            0x1002 | 0x1022 => Maker::Amd,
            0x10de => Maker::Nvidia,
            _ => Maker::Other,
        }
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Maker::Intel => Some("Intel"),
            Maker::Amd => Some("AMD"),
            Maker::Nvidia => Some("NVIDIA"),
            Maker::Other => None,
        }
    }
}

#[must_use]
pub(super) fn read(root: &Path) -> Vec<Graphics> {
    let cards = pci::devices(root, pci::GRAPHICS);
    if cards.is_empty() {
        return Vec::new();
    }
    let pci_names =
        fs::read_to_string(root.join(pci::NAMES.trim_start_matches('/'))).unwrap_or_default();
    let mut graphics: Vec<Graphics> = cards
        .iter()
        .filter_map(|card| chip(root, card, &pci_names))
        .collect();
    graphics.sort_by_key(|chip| !chip.built_in);
    graphics
}

fn chip(root: &Path, card: &Path, pci_names: &str) -> Option<Graphics> {
    let id = pci::id_of(card)?;
    let maker = Maker::of(id);
    let listed = || id.name_in(pci_names).map(|name| short_name(maker, &name));
    let name = match maker {
        Maker::Amd => amd_name(root, card, id).or_else(listed),
        _ => listed(),
    }
    .or_else(|| Some(format!("{} graphics", maker.name()?)))?;
    Some(Graphics {
        name,
        maker: maker.name(),
        built_in: is_built_in(maker, card),
    })
}

fn is_built_in(maker: Maker, card: &Path) -> bool {
    match maker {
        Maker::Intel => fs::canonicalize(card)
            .is_ok_and(|device| device.file_name() == Some(INTEL_BUILT_IN_SLOT.as_ref())),
        Maker::Amd => sysfs::sorted_entries(&card.join(HWMON))
            .iter()
            .any(|sensors| sensors.join(APU_ONLY_SENSOR).exists()),
        Maker::Nvidia | Maker::Other => false,
    }
}

fn amd_name(root: &Path, card: &Path, id: PciId) -> Option<String> {
    let revision = sysfs::text(&card.join("revision"))?;
    let revision = u8::from_str_radix(revision.trim_start_matches(HEX_PREFIX), 16).ok()?;
    let names = fs::read_to_string(root.join(AMD_NAMES)).ok()?;
    let name = names.lines().find_map(|line| {
        let mut fields = line.splitn(3, ',').map(str::trim);
        let device = u16::from_str_radix(fields.next()?, 16).ok()?;
        let listed_revision = u8::from_str_radix(fields.next()?, 16).ok()?;
        (device == id.device && listed_revision == revision).then(|| fields.next())?
    })?;
    Some(short_name(Maker::Amd, name))
}

#[must_use]
pub fn marketing_name(pci_name: &str) -> &str {
    pci_name
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .map_or(pci_name, |(inside, _)| inside.trim())
}

fn short_name(maker: Maker, listed: &str) -> String {
    let mut name = marketing_name(listed);
    if let Some(maker) = maker.name() {
        name = name
            .strip_prefix(maker)
            .and_then(|name| name.strip_prefix(' '))
            .filter(|name| *name != "Graphics")
            .unwrap_or(name);
    }
    if maker == Maker::Intel {
        name = INTEL_FAMILIES
            .iter()
            .find_map(|family| name.find(family))
            .map_or(name, |at| &name[at..]);
    }
    while let Some(shorter) = ENDINGS.iter().find_map(|ending| name.strip_suffix(ending)) {
        name = shorter;
    }
    let name = match maker {
        Maker::Intel => name.replacen("Arc Graphics ", "Arc ", 1),
        Maker::Amd => name
            .strip_suffix(" Graphics")
            .filter(|name| *name != "Radeon")
            .unwrap_or(name)
            .to_string(),
        Maker::Nvidia | Maker::Other => name.to_string(),
    };
    with_open_slashes(&name)
}

fn with_open_slashes(name: &str) -> String {
    name.split('/')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" / ")
}

#[cfg(test)]
mod tests;
