const HEX: u32 = 16;
const DIGITS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Registry {
    Usb,
    Bluetooth,
}

impl Registry {
    pub(super) const ALL: [Registry; 2] = [Registry::Usb, Registry::Bluetooth];

    #[must_use]
    pub(super) fn index_name(self) -> &'static str {
        match self {
            Registry::Usb => "pid",
            Registry::Bluetooth => "btpid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ModelNumber {
    registry: Registry,
    vendor: u16,
    product: u16,
}

impl ModelNumber {
    #[must_use]
    pub(crate) fn of_modalias(modalias: &str) -> Option<ModelNumber> {
        let (registry, numbers) = modalias.split_once(":v")?;
        let registry = match registry {
            "usb" => Registry::Usb,
            "bluetooth" => Registry::Bluetooth,
            _ => return None,
        };
        let (vendor, rest) = numbers.split_once('p')?;
        Some(ModelNumber {
            registry,
            vendor: four_digits(vendor)?,
            product: four_digits(rest.get(..DIGITS)?)?,
        })
    }

    #[must_use]
    pub(super) fn listed_as(registry: Registry, text: &str) -> Option<ModelNumber> {
        let (vendor, product) = text.split_once(':')?;
        Some(ModelNumber {
            registry,
            vendor: four_digits(vendor)?,
            product: four_digits(product)?,
        })
    }
}

fn four_digits(text: &str) -> Option<u16> {
    let whole = text.len() == DIGITS && text.chars().all(|c| c.is_ascii_hexdigit());
    whole.then(|| u16::from_str_radix(text, HEX).ok()).flatten()
}
