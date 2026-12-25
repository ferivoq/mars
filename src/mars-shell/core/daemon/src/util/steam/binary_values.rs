const SECTION: u8 = 0;
const TEXT: u8 = 1;
const INT32: u8 = 2;
const FLOAT32: u8 = 3;
const POINTER: u8 = 4;
const COLOR: u8 = 6;
const UINT64: u8 = 7;
const SECTION_END: u8 = 8;
const INT64: u8 = 10;

pub(super) struct Reader<'bytes> {
    bytes: &'bytes [u8],
    at: usize,
}

impl<'bytes> Reader<'bytes> {
    #[must_use]
    pub(super) fn starting_at(bytes: &'bytes [u8], at: usize) -> Reader<'bytes> {
        Reader { bytes, at }
    }

    #[must_use]
    pub(super) fn is_at_the_end(&self) -> bool {
        self.at >= self.bytes.len()
    }

    pub(super) fn take(&mut self, count: usize) -> Option<&'bytes [u8]> {
        let end = self.at.checked_add(count)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    pub(super) fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub(super) fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    pub(super) fn index(&mut self) -> Option<usize> {
        usize::try_from(self.u32()?).ok()
    }

    pub(super) fn text(&mut self) -> Option<String> {
        let rest = self.bytes.get(self.at..)?;
        let length = rest.iter().position(|&byte| byte == 0)?;
        self.at += length + 1;
        Some(String::from_utf8_lossy(&rest[..length]).into_owned())
    }
}

pub(super) enum Value {
    Text(String),
    Number(u32),
}

pub(super) fn each_value<'keys>(
    values: &mut Reader<'_>,
    keys: &'keys [String],
    path: &mut Vec<&'keys str>,
    found: &mut dyn FnMut(&[&str], Value),
) -> Option<()> {
    loop {
        let kind = values.byte()?;
        if kind == SECTION_END {
            return Some(());
        }
        path.push(keys.get(values.index()?)?);
        match kind {
            SECTION => each_value(values, keys, path, found)?,
            TEXT => found(path, Value::Text(values.text()?)),
            INT32 => found(path, Value::Number(values.u32()?)),
            FLOAT32 | POINTER | COLOR => {
                values.take(4)?;
            }
            UINT64 | INT64 => {
                values.take(8)?;
            }
            _ => return None,
        }
        path.pop();
    }
}
