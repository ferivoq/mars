use xkbcommon::xkb;

use super::keyboard::{Keyboard, Layout};

const RIGHT_ALT: u32 = 108;
const PLAIN: xkb::LevelIndex = 0;
const FIRST_LAYOUT: xkb::LayoutIndex = 0;
const DEAD_KEYS: [(xkb::Keysym, &str); 14] = [
    (xkb::Keysym::dead_grave, "`"),
    (xkb::Keysym::dead_acute, "´"),
    (xkb::Keysym::dead_circumflex, "^"),
    (xkb::Keysym::dead_tilde, "~"),
    (xkb::Keysym::dead_macron, "¯"),
    (xkb::Keysym::dead_breve, "˘"),
    (xkb::Keysym::dead_abovedot, "˙"),
    (xkb::Keysym::dead_diaeresis, "¨"),
    (xkb::Keysym::dead_abovering, "°"),
    (xkb::Keysym::dead_doubleacute, "˝"),
    (xkb::Keysym::dead_caron, "ˇ"),
    (xkb::Keysym::dead_cedilla, "¸"),
    (xkb::Keysym::dead_ogonek, "˛"),
    (xkb::Keysym::dead_greek, "µ"),
];

fn printed_rows() -> [Vec<u32>; 4] {
    [
        [49].into_iter().chain(10..=21).collect(),
        (24..=35).chain([51]).collect(),
        (38..=48).collect(),
        (52..=61).collect(),
    ]
}

fn keymap(layout: &str, variant: &str) -> Option<xkb::Keymap> {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    xkb::Keymap::new_from_names(
        &context,
        "",
        "",
        layout,
        variant,
        None,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
}

fn symbol(keymap: &xkb::Keymap, keycode: u32, layout: xkb::LayoutIndex) -> Option<xkb::Keysym> {
    keymap
        .key_get_syms_by_level(xkb::Keycode::new(keycode), layout, PLAIN)
        .first()
        .copied()
}

fn printed(symbol: xkb::Keysym) -> String {
    if let Some((_, mark)) = DEAD_KEYS.iter().find(|(dead, _)| *dead == symbol) {
        return (*mark).to_string();
    }
    let typed: String = xkb::keysym_to_utf8(symbol)
        .chars()
        .filter(|character| !character.is_control())
        .collect();
    let capital = typed.to_uppercase();
    if capital.chars().count() == typed.chars().count() {
        capital
    } else {
        typed
    }
}

#[must_use]
pub(super) fn letters(layout: &Layout) -> Option<Vec<Vec<String>>> {
    let keymap = keymap(&layout.layout, &layout.variant)?;
    let key = |code| symbol(&keymap, code, FIRST_LAYOUT).map_or_else(String::new, printed);
    let rows = printed_rows()
        .into_iter()
        .map(|row| row.into_iter().map(key).collect())
        .collect();
    Some(rows)
}

pub(super) async fn right_alt_is_taken_by(keyboard: &Keyboard) -> bool {
    let (layout, variant) = (keyboard.kb_layout(), keyboard.kb_variant());
    tokio::task::spawn_blocking(move || right_alt_types_letters(&layout, &variant))
        .await
        .unwrap_or(true)
}

fn right_alt_types_letters(kb_layout: &str, kb_variant: &str) -> bool {
    let Some(keymap) = keymap(kb_layout, kb_variant) else {
        return true;
    };
    (0..keymap.num_layouts_for_key(xkb::Keycode::new(RIGHT_ALT)))
        .any(|layout| symbol(&keymap, RIGHT_ALT, layout) == Some(xkb::Keysym::ISO_Level3_Shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(layout: &str, variant: &str) -> Vec<String> {
        letters(&Layout {
            layout: layout.into(),
            variant: variant.into(),
        })
        .unwrap()
        .into_iter()
        .map(|row| row.concat())
        .collect()
    }

    #[test]
    fn a_layout_shows_what_its_keys_type() {
        assert_eq!(
            rows("us", ""),
            [
                "`1234567890-=",
                "QWERTYUIOP[]\\",
                "ASDFGHJKL;'",
                "ZXCVBNM,./"
            ]
        );
        assert_eq!(rows("de", "")[1], "QWERTZUIOPÜ+#");
        assert_eq!(rows("de", "")[0], "^1234567890ß´");
        assert_eq!(rows("ru", "")[2], "ФЫВАПРОЛДЖЭ");
        assert!(rows("us", "dvorak")[1].contains("PYFGCRL"));
    }

    #[test]
    fn a_layout_nobody_knows_has_no_letters() {
        let unknown = Layout {
            layout: "nowhere".into(),
            variant: String::new(),
        };
        assert_eq!(letters(&unknown), None);
    }

    #[test]
    fn right_alt_is_free_only_while_no_layout_types_with_it() {
        assert!(!right_alt_types_letters("us", ""));
        assert!(right_alt_types_letters("de", ""));
        assert!(right_alt_types_letters("us,de", ","));
        assert!(right_alt_types_letters("us", "intl"));
    }
}
