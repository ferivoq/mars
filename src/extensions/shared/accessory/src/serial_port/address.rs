const BYTES: usize = 6;
const DIGITS_PER_BYTE: usize = 2;
const HEXADECIMAL: u32 = 16;
const SEPARATOR: char = ':';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Address([u8; BYTES]);

impl Address {
    #[must_use]
    pub(crate) fn of_property(text: &str) -> Option<Address> {
        let mut bytes = [0; BYTES];
        let mut parts = text.split(SEPARATOR);
        for byte in &mut bytes {
            let part = parts.next()?;
            let all_digits = part.bytes().all(|digit| digit.is_ascii_hexdigit());
            if part.len() != DIGITS_PER_BYTE || !all_digits {
                return None;
            }
            *byte = u8::from_str_radix(part, HEXADECIMAL).ok()?;
        }
        parts.next().is_none().then_some(Address(bytes))
    }

    #[must_use]
    pub(crate) fn in_reading_order(self) -> [u8; BYTES] {
        self.0
    }

    #[must_use]
    pub(super) fn last_byte_first(self) -> [u8; BYTES] {
        let mut bytes = self.0;
        bytes.reverse();
        bytes
    }
}

#[cfg(test)]
mod tests;
