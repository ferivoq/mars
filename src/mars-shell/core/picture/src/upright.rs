use std::io::Cursor;

use exif::{In, Reader, Tag};

use crate::picture::Picture;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Upright,
    Mirrored,
    UpsideDown,
    MirroredUpsideDown,
    MirroredTurnedLeft,
    TurnedLeft,
    MirroredTurnedRight,
    TurnedRight,
}

impl Orientation {
    #[must_use]
    pub fn of(data: &[u8]) -> Orientation {
        let noted = Reader::new()
            .read_from_container(&mut Cursor::new(data))
            .ok()
            .and_then(|exif| {
                exif.get_field(Tag::Orientation, In::PRIMARY)?
                    .value
                    .get_uint(0)
            });
        match noted {
            Some(2) => Orientation::Mirrored,
            Some(3) => Orientation::UpsideDown,
            Some(4) => Orientation::MirroredUpsideDown,
            Some(5) => Orientation::MirroredTurnedLeft,
            Some(6) => Orientation::TurnedLeft,
            Some(7) => Orientation::MirroredTurnedRight,
            Some(8) => Orientation::TurnedRight,
            _ => Orientation::Upright,
        }
    }

    const fn swaps_sides(self) -> bool {
        matches!(
            self,
            Orientation::MirroredTurnedLeft
                | Orientation::TurnedLeft
                | Orientation::MirroredTurnedRight
                | Orientation::TurnedRight
        )
    }
}

impl Picture {
    #[must_use]
    pub fn turned(self, stored: Orientation) -> Picture {
        if stored == Orientation::Upright {
            return self;
        }
        let (right, bottom) = (self.width.saturating_sub(1), self.height.saturating_sub(1));
        let (width, height) = if stored.swaps_sides() {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let step = self.channels.count();
        let mut samples = Vec::with_capacity(self.samples.len());
        for y in 0..height {
            for x in 0..width {
                let (from_x, from_y) = match stored {
                    Orientation::Upright => (x, y),
                    Orientation::Mirrored => (right - x, y),
                    Orientation::UpsideDown => (right - x, bottom - y),
                    Orientation::MirroredUpsideDown => (x, bottom - y),
                    Orientation::MirroredTurnedLeft => (y, x),
                    Orientation::TurnedLeft => (y, bottom - x),
                    Orientation::MirroredTurnedRight => (right - y, bottom - x),
                    Orientation::TurnedRight => (right - y, x),
                };
                let start = (from_y * self.width + from_x) * step;
                samples.extend_from_slice(&self.samples[start..start + step]);
            }
        }
        Picture {
            width,
            height,
            channels: self.channels,
            samples,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::Channels;

    const ORIENTATION_VALUE_AT: usize = 24;
    const EXIF_JPEG: [u8; 40] = [
        0xff, 0xd8, 0xff, 0xe1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0, 0, b'M', b'M', 0, 42, 0, 0,
        0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0xff, 0xd9,
    ];

    fn jpeg_noting(orientation: u8) -> Vec<u8> {
        let mut data = EXIF_JPEG.to_vec();
        data[ORIENTATION_VALUE_AT + 7] = orientation;
        data
    }

    fn numbered() -> Picture {
        Picture {
            width: 3,
            height: 2,
            channels: Channels::Grey,
            samples: vec![1, 2, 3, 4, 5, 6],
        }
    }

    #[test]
    fn a_photo_is_turned_as_its_exif_says() {
        for (noted, width, samples) in [
            (1, 3, [1, 2, 3, 4, 5, 6]),
            (2, 3, [3, 2, 1, 6, 5, 4]),
            (3, 3, [6, 5, 4, 3, 2, 1]),
            (4, 3, [4, 5, 6, 1, 2, 3]),
            (5, 2, [1, 4, 2, 5, 3, 6]),
            (6, 2, [4, 1, 5, 2, 6, 3]),
            (7, 2, [6, 3, 5, 2, 4, 1]),
            (8, 2, [3, 6, 2, 5, 1, 4]),
        ] {
            let upright = numbered().turned(Orientation::of(&jpeg_noting(noted)));
            assert_eq!(
                (upright.width, upright.height),
                (width, 6 / width),
                "{noted}"
            );
            assert_eq!(upright.samples, samples, "{noted}");
        }
    }

    #[test]
    fn a_picture_with_no_exif_is_upright() {
        assert_eq!(Orientation::of(b"no picture"), Orientation::Upright);
    }
}
