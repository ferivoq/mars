use mars_ext_accessory::Operation;
use thiserror::Error;

use super::characteristic::Characteristic;
use super::forbidden;

const LONGEST: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub characteristic: Characteristic,
    pub uuid: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Written {
    bytes: [u8; LONGEST],
    length: usize,
}

impl Written {
    #[must_use]
    pub(super) fn of<const N: usize>(value: [u8; N]) -> Written {
        const { assert!(N <= LONGEST) };
        let mut bytes = [0; LONGEST];
        bytes[..N].copy_from_slice(&value);
        Written { bytes, length: N }
    }

    #[must_use]
    pub(super) fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Read(Place),
    Write(Place, Written),
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("{:02x?} is never written to the accessory's {characteristic:?}", .value.as_slice())]
pub(super) struct NeverWritten {
    characteristic: Characteristic,
    value: Written,
}

impl Request {
    pub(super) fn operation(self) -> Result<Operation, NeverWritten> {
        match self {
            Request::Read(place) => Ok(Operation::Read(place.uuid)),
            Request::Write(place, value) => {
                if !forbidden::writable(place.characteristic, value.as_slice()) {
                    return Err(NeverWritten {
                        characteristic: place.characteristic,
                        value,
                    });
                }
                Ok(Operation::Write {
                    characteristic: place.uuid,
                    value: value.as_slice().to_vec(),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TONE: Place = Place {
        characteristic: Characteristic::Tone,
        uuid: "0000aa33-0000-1000-8000-00805f9b34fb",
    };

    #[test]
    fn a_value_keeps_its_bytes_and_its_length() {
        assert_eq!(Written::of([7]).as_slice(), [7]);
        assert_eq!(Written::of([1, 2, 3]).as_slice(), [1, 2, 3]);
        assert_eq!(Written::of([9; 8]).as_slice(), [9; 8]);
        assert_ne!(Written::of([0]), Written::of([0, 0]));
    }

    #[test]
    fn a_read_names_the_uuid_of_its_place() {
        let read = Request::Read(TONE).operation();
        assert_eq!(read, Ok(Operation::Read(TONE.uuid)));
    }

    #[test]
    fn a_write_carries_its_bytes_to_the_uuid_of_its_place() {
        let write = Request::Write(TONE, Written::of([2])).operation();
        let expected = Operation::Write {
            characteristic: TONE.uuid,
            value: vec![2],
        };
        assert_eq!(write, Ok(expected));
    }

    #[test]
    fn a_value_outside_the_list_is_refused_while_building_and_says_what_it_was() {
        let refused = Request::Write(TONE, Written::of([7]))
            .operation()
            .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "[07] is never written to the accessory's Tone"
        );
    }
}
