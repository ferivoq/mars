use thiserror::Error;

use super::frame::Frames;

const ASKED_EMPTY_ALL_THE_SAME: [u8; 2] = [0x22, 0x29];

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("{0:#04x} is never sent to the earbuds")]
pub(super) struct NeverSent(pub u8);

#[must_use]
pub(super) fn never_sent(id: u8) -> bool {
    matches!(
        id,
        0x0f | 0x20..=0x3d
            | 0x4c
            | 0x50
            | 0x52
            | 0x53
            | 0x56
            | 0xac
            | 0xaf
            | 0xb0..=0xbe
            | 0xc3
            | 0xc7
            | 0xcc
            | 0xd4
            | 0xea
    )
}

pub(super) fn sendable(id: u8, payload: &[u8]) -> Result<(), NeverSent> {
    let asked_empty = payload.is_empty() && ASKED_EMPTY_ALL_THE_SAME.contains(&id);
    if never_sent(id) && !asked_empty {
        Err(NeverSent(id))
    } else {
        Ok(())
    }
}

#[must_use]
pub(super) fn frame_never_sent(bytes: &[u8]) -> bool {
    let mut frames = Frames::default();
    frames.received(bytes);
    match (frames.next(), frames.next()) {
        (Some(frame), None) => sendable(frame.id, &frame.payload).is_err(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_on_the_list_is_refused_whatever_it_carries() {
        for id in [0xd4, 0x50, 0x52, 0x53, 0x56, 0xb0, 0xbe, 0x20, 0x3d, 0x0f] {
            assert_eq!(sendable(id, &[]), Err(NeverSent(id)), "{id:#04x}");
            assert_eq!(sendable(id, &[1]), Err(NeverSent(id)), "{id:#04x}");
        }
    }

    #[test]
    fn the_two_details_on_the_list_are_let_through_only_empty() {
        for id in ASKED_EMPTY_ALL_THE_SAME {
            assert!(never_sent(id), "{id:#04x}");
            assert_eq!(sendable(id, &[]), Ok(()), "{id:#04x}");
            assert_eq!(sendable(id, &[0]), Err(NeverSent(id)), "{id:#04x}");
        }
    }

    #[test]
    fn a_frame_is_never_sent_when_its_id_is_on_the_list_or_it_is_no_whole_frame() {
        use crate::frame;

        assert!(frame_never_sent(&frame::encoded(0xd4, &[])));
        assert!(frame_never_sent(&frame::encoded(0x22, &[0])));
        assert!(!frame_never_sent(&frame::encoded(0x22, &[])));
        assert!(!frame_never_sent(&frame::encoded(0x78, &[1])));
        assert!(frame_never_sent(&[0xfd, 0x03]));
        assert!(frame_never_sent(&[]));
        let two = [frame::encoded(0x78, &[1]), frame::encoded(0x78, &[1])].concat();
        assert!(frame_never_sent(&two));
    }

    #[test]
    fn an_id_off_the_list_is_let_through() {
        for id in [0x1f, 0x3e, 0x68, 0x78, 0x92, 0xa0, 0xa1, 0xbf] {
            assert_eq!(sendable(id, &[1, 2]), Ok(()), "{id:#04x}");
        }
    }
}
