use std::ops::Range;
use std::str;

const MODEL_NUMBER: u8 = 0x22;
const SERIAL_NUMBER: u8 = 0x29;
const SOFTWARE_VERSION: u8 = 0x68;
const TEXT_END: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Detail {
    ModelNumber,
    SerialNumber,
    SoftwareVersion,
}

struct BothSides {
    left: Range<usize>,
    right: Range<usize>,
}

impl Detail {
    pub(super) const ALL: &'static [Detail] = &[
        Detail::ModelNumber,
        Detail::SerialNumber,
        Detail::SoftwareVersion,
    ];

    #[must_use]
    pub(super) fn id(self) -> u8 {
        match self {
            Detail::ModelNumber => MODEL_NUMBER,
            Detail::SerialNumber => SERIAL_NUMBER,
            Detail::SoftwareVersion => SOFTWARE_VERSION,
        }
    }

    #[must_use]
    pub(super) fn key(self) -> &'static str {
        match self {
            Detail::ModelNumber => "model_number",
            Detail::SerialNumber => "serial_number",
            Detail::SoftwareVersion => "software_version",
        }
    }

    #[must_use]
    pub(super) fn name(self) -> &'static str {
        match self {
            Detail::ModelNumber => "Model number",
            Detail::SerialNumber => "Serial number",
            Detail::SoftwareVersion => "Software version",
        }
    }

    fn in_answer(self) -> BothSides {
        match self {
            Detail::ModelNumber => BothSides {
                left: 0..14,
                right: 14..28,
            },
            Detail::SerialNumber => BothSides {
                left: 0..11,
                right: 11..22,
            },
            Detail::SoftwareVersion => BothSides {
                left: 2..22,
                right: 22..42,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Answer {
    pub detail: Detail,
    pub left: Option<String>,
    pub right: Option<String>,
}

impl Answer {
    #[must_use]
    pub(super) fn in_message(id: u8, payload: &[u8]) -> Option<Answer> {
        let mut details = Detail::ALL.iter().copied();
        let detail = details.find(|detail| detail.id() == id)?;
        let at = detail.in_answer();
        Some(Answer {
            detail,
            left: text(payload.get(at.left)?),
            right: text(payload.get(at.right)?),
        })
    }
}

fn text(field: &[u8]) -> Option<String> {
    let written = field.split(|byte| *byte == TEXT_END).next()?;
    let text = str::from_utf8(written).ok()?.trim();
    let readable = text
        .chars()
        .all(|letter| letter.is_ascii_graphic() || letter == ' ');
    (readable && !text.is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field<const BYTES: usize>(text: &str) -> [u8; BYTES] {
        let mut field = [0; BYTES];
        field[..text.len()].copy_from_slice(text.as_bytes());
        field
    }

    fn answer(detail: Detail, left: Option<&str>, right: Option<&str>) -> Answer {
        Answer {
            detail,
            left: left.map(String::from),
            right: right.map(String::from),
        }
    }

    #[test]
    fn model_numbers_are_fourteen_bytes_a_side() {
        let payload = [field::<14>("SM-R640NZKAEUA"), field::<14>("SM-R640NZKAEUA")].concat();
        assert_eq!(
            Answer::in_message(MODEL_NUMBER, &payload),
            Some(answer(
                Detail::ModelNumber,
                Some("SM-R640NZKAEUA"),
                Some("SM-R640NZKAEUA")
            ))
        );
        assert_eq!(Answer::in_message(MODEL_NUMBER, &payload[..27]), None);
    }

    #[test]
    fn serial_numbers_are_eleven_bytes_a_side_and_an_empty_side_has_none() {
        let payload = [field::<11>("R3AB12CDEFG"), field::<11>("")].concat();
        assert_eq!(
            Answer::in_message(SERIAL_NUMBER, &payload),
            Some(answer(Detail::SerialNumber, Some("R3AB12CDEFG"), None))
        );
        assert_eq!(Answer::in_message(SERIAL_NUMBER, &payload[..21]), None);
    }

    #[test]
    fn software_versions_are_twenty_bytes_a_side_after_the_two_hardware_bytes() {
        let mut payload = vec![7, 7];
        payload.extend(field::<20>("R640XXU0AYL1"));
        payload.extend(field::<20>("R640XXU0AYK3"));
        payload.extend([3, 3]);
        assert_eq!(
            Answer::in_message(SOFTWARE_VERSION, &payload),
            Some(answer(
                Detail::SoftwareVersion,
                Some("R640XXU0AYL1"),
                Some("R640XXU0AYK3")
            ))
        );
        assert_eq!(Answer::in_message(SOFTWARE_VERSION, &payload[..41]), None);
    }

    #[test]
    fn text_that_is_not_plain_letters_is_not_shown_and_other_ids_are_no_answer() {
        let mut payload = [field::<11>("R3AB12CDEFG"), field::<11>("R3AB12CDEFH")].concat();
        payload[3] = 0x07;
        payload[14] = 0xff;
        assert_eq!(
            Answer::in_message(SERIAL_NUMBER, &payload),
            Some(answer(Detail::SerialNumber, None, None))
        );
        assert_eq!(Answer::in_message(0x26, &payload), None);
    }
}
