const HEAD_BYTES: usize = 38;
const NAME_AT: usize = 6;
const QUIET: u8 = 0;
const AWARE: u8 = 1;

const PROMPT_NAMES: [(u16, &str); 6] = [
    (0x0001, "Quiet"),
    (0x0002, "Aware"),
    (0x000b, "Work"),
    (0x000c, "Music"),
    (0x0022, "Immersion"),
    (0x0024, "Cinema"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub index: u8,
    pub name: String,
}

impl Slot {
    #[must_use]
    pub(crate) fn key_of(index: u8) -> String {
        match index {
            QUIET => "quiet".to_string(),
            AWARE => "aware".to_string(),
            custom => format!("mode_{custom}"),
        }
    }

    #[must_use]
    pub(crate) fn always_there() -> Vec<Slot> {
        vec![Slot::named(QUIET, "Quiet"), Slot::named(AWARE, "Aware")]
    }

    fn named(index: u8, name: &str) -> Slot {
        Slot {
            index,
            name: name.to_string(),
        }
    }

    #[must_use]
    pub(crate) fn offered(config: &[u8]) -> Option<Slot> {
        let head = config.get(..HEAD_BYTES)?;
        let (index, editable, configured) = (head[0], head[3] != 0, head[4] != 0);
        let prompt = u16::from_be_bytes([head[1], head[2]]);
        let written = head[NAME_AT..].split(|byte| *byte == 0).next()?;
        let written = std::str::from_utf8(written).ok()?.trim();
        let mut prompts = PROMPT_NAMES.iter();
        let spoken = prompts.find(|(id, _)| *id == prompt).map(|(_, name)| *name);
        let preset = matches!(index, QUIET | AWARE) || !editable;
        let name = match (written, spoken, index) {
            ("", Some(spoken), _) => spoken,
            ("", None, QUIET) => "Quiet",
            ("", None, AWARE) => "Aware",
            ("", None, _) => return None,
            (written, _, _) => written,
        };
        (preset || configured).then(|| Slot::named(index, name))
    }
}
