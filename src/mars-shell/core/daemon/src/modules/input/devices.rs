use std::fs;
use std::path::Path;

use crate::util::system_root;

const DEVICE_LIST: &str = "proc/bus/input/devices";
const EVENT_NUMBERS: &str = "sys/class/input";
const UDEV_RECORDS: &str = "run/udev/data";
const INTERNAL: &str = "E:ID_INTEGRATION=internal";
const WORD_BITS: usize = 64;
const HEX: u32 = 16;
const SAME_NAME_MARK: char = '-';

const USB_BUS: u16 = 0x03;
const BLUETOOTH_BUS: u16 = 0x05;
const VIRTUAL_BUS: u16 = 0x06;
const PS2_BUS: u16 = 0x11;
const APPLE_VENDORS: [u16; 2] = [0x05ac, 0x004c];

const POINTER: usize = 0;
const DIRECT: usize = 1;
const BUTTON_PAD: usize = 2;
const POINTING_STICK: usize = 5;

const LETTERS: [usize; 4] = [16, 30, 44, 50];
const SPACE: usize = 57;
const NUMBER_PAD: [usize; 3] = [71, 76, 81];
const LEFT_BUTTON: usize = 0x110;
const PEN: usize = 0x140;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Bits {
    words: Vec<u64>,
}

impl Bits {
    fn parsed(text: &str) -> Bits {
        let words = text
            .split_whitespace()
            .rev()
            .map(|word| u64::from_str_radix(word, HEX).unwrap_or_default())
            .collect();
        Bits { words }
    }

    fn has(&self, bit: usize) -> bool {
        self.words
            .get(bit / WORD_BITS)
            .is_some_and(|word| word >> (bit % WORD_BITS) & 1 == 1)
    }

    fn any(&self) -> bool {
        self.words.iter().any(|word| *word != 0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Device {
    name: String,
    bus: u16,
    vendor: u16,
    product: String,
    place: String,
    unique: String,
    event: String,
    properties: Bits,
    keys: Bits,
    relative: Bits,
    absolute: Bits,
}

impl Device {
    fn parsed(paragraph: &str) -> Device {
        let mut device = Device::default();
        for line in paragraph.lines() {
            let Some((kind, rest)) = line.split_once(": ") else {
                continue;
            };
            match (kind, rest.split_once('=')) {
                ("I", _) => device.identify(rest),
                ("N", Some((_, name))) => device.name = name.trim_matches('"').to_string(),
                ("P", Some((_, place))) => device.place = parent_place(place).to_string(),
                ("U", Some((_, unique))) => device.unique = unique.to_string(),
                ("H", Some((_, handlers))) => device.event = event_of(handlers).to_string(),
                ("B", Some(("PROP", bits))) => device.properties = Bits::parsed(bits),
                ("B", Some(("KEY", bits))) => device.keys = Bits::parsed(bits),
                ("B", Some(("REL", bits))) => device.relative = Bits::parsed(bits),
                ("B", Some(("ABS", bits))) => device.absolute = Bits::parsed(bits),
                _ => {}
            }
        }
        device
    }

    fn identify(&mut self, ids: &str) {
        for (key, value) in ids.split_whitespace().filter_map(|id| id.split_once('=')) {
            match key {
                "Bus" => self.bus = u16::from_str_radix(value, HEX).unwrap_or_default(),
                "Vendor" => self.vendor = u16::from_str_radix(value, HEX).unwrap_or_default(),
                "Product" => self.product = value.to_string(),
                _ => {}
            }
        }
    }

    fn is_touchpad(&self) -> bool {
        self.absolute.any()
            && self.properties.has(POINTER)
            && !self.properties.has(DIRECT)
            && !self.keys.has(PEN)
    }

    fn is_mouse(&self) -> bool {
        self.keys.has(LEFT_BUTTON)
            && (self.relative.any() || self.absolute.any())
            && self.bus != VIRTUAL_BUS
            && !self.properties.has(DIRECT)
            && !self.keys.has(PEN)
            && !self.is_touchpad()
    }

    fn is_unused_ps2_port(&self) -> bool {
        self.bus == PS2_BUS && !self.properties.has(POINTING_STICK)
    }

    fn is_keyboard(&self) -> bool {
        self.bus != VIRTUAL_BUS
            && self.keys.has(SPACE)
            && LETTERS.iter().all(|letter| self.keys.has(*letter))
    }

    fn is_of_one_piece_with(&self, other: &Device) -> bool {
        (self.bus, self.vendor, &self.product) == (other.bus, other.vendor, &other.product)
            && (&self.place, &self.unique) == (&other.place, &other.unique)
    }

    fn is_external(&self, root: &Path) -> bool {
        match self.bus {
            BLUETOOTH_BUS => true,
            USB_BUS => !udev_says_internal(root, &self.event),
            _ => false,
        }
    }

    fn hyprland_name(&self) -> String {
        self.name
            .chars()
            .map(|character| match character {
                ' ' | ',' | '\n' => SAME_NAME_MARK,
                other => other.to_ascii_lowercase(),
            })
            .collect()
    }
}

fn parent_place(place: &str) -> &str {
    place.rsplit_once('/').map_or(place, |(parent, _)| parent)
}

fn event_of(handlers: &str) -> &str {
    handlers
        .split_whitespace()
        .find(|handler| handler.starts_with("event"))
        .unwrap_or_default()
}

fn udev_says_internal(root: &Path, event: &str) -> bool {
    let number = root.join(EVENT_NUMBERS).join(event).join("dev");
    let Ok(number) = fs::read_to_string(number) else {
        return false;
    };
    let record = root.join(UDEV_RECORDS).join(format!("c{}", number.trim()));
    fs::read_to_string(record).is_ok_and(|record| record.lines().any(|line| line == INTERNAL))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AttachedKeyboard {
    pub name: String,
    pub hyprland_names: Vec<String>,
    pub external: bool,
    pub from_apple: bool,
    pub claims_number_pad: bool,
}

impl AttachedKeyboard {
    #[must_use]
    pub(super) fn key(&self) -> &str {
        self.hyprland_names.first().map_or("", |name| name.as_str())
    }

    #[must_use]
    pub(super) fn is(&self, hyprland_name: &str) -> bool {
        self.hyprland_names.iter().any(|name| {
            hyprland_name
                .strip_prefix(name.as_str())
                .is_some_and(|rest| {
                    rest.is_empty()
                        || rest.strip_prefix(SAME_NAME_MARK).is_some_and(|number| {
                            !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())
                        })
                })
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Attached {
    pub touchpads: Vec<String>,
    pub clickpad: bool,
    pub mouse: bool,
    pub keyboards: Vec<AttachedKeyboard>,
}

impl Attached {
    pub(super) async fn read() -> Option<Attached> {
        let read = tokio::task::spawn_blocking(|| Attached::in_root(&system_root())).await;
        read.ok().flatten()
    }

    fn in_root(root: &Path) -> Option<Attached> {
        let list = fs::read(root.join(DEVICE_LIST)).ok()?;
        let devices: Vec<Device> = String::from_utf8_lossy(&list)
            .split("\n\n")
            .map(Device::parsed)
            .collect();
        let touchpads: Vec<&Device> = devices.iter().filter(|one| one.is_touchpad()).collect();
        let is_part_of_a_touchpad =
            |device: &Device| touchpads.iter().any(|pad| pad.is_of_one_piece_with(device));
        let mouse = devices.iter().any(|device| {
            device.is_mouse()
                && !is_part_of_a_touchpad(device)
                && (touchpads.is_empty() || !device.is_unused_ps2_port())
        });
        Some(Attached {
            touchpads: touchpads.iter().map(|pad| pad.hyprland_name()).collect(),
            clickpad: touchpads.iter().any(|pad| pad.properties.has(BUTTON_PAD)),
            mouse,
            keyboards: keyboards_in(root, &devices),
        })
    }

    #[must_use]
    pub(super) fn number_pad_claimed(&self) -> bool {
        self.keyboards
            .iter()
            .any(|keyboard| keyboard.external && keyboard.claims_number_pad)
    }

    #[must_use]
    pub(super) fn is_built_in(&self, hyprland_name: &str) -> bool {
        self.keyboards
            .iter()
            .any(|keyboard| !keyboard.external && keyboard.is(hyprland_name))
    }
}

fn keyboards_in(root: &Path, devices: &[Device]) -> Vec<AttachedKeyboard> {
    let mut pieces: Vec<Vec<&Device>> = Vec::new();
    for device in devices.iter().filter(|device| device.is_keyboard()) {
        match pieces
            .iter_mut()
            .find(|piece| piece[0].is_of_one_piece_with(device))
        {
            Some(piece) => piece.push(device),
            None => pieces.push(vec![device]),
        }
    }
    pieces
        .iter()
        .map(|piece| AttachedKeyboard {
            name: shortest_name(piece),
            hyprland_names: piece.iter().map(|device| device.hyprland_name()).collect(),
            external: piece[0].is_external(root),
            from_apple: APPLE_VENDORS.contains(&piece[0].vendor),
            claims_number_pad: piece
                .iter()
                .any(|device| NUMBER_PAD.iter().all(|key| device.keys.has(*key))),
        })
        .collect()
}

fn shortest_name(piece: &[&Device]) -> String {
    piece
        .iter()
        .map(|device| device.name.trim())
        .min_by_key(|name| name.len())
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests;
