use std::path::Path;

use super::app_info::{self, AppInfo};
use super::installed;

pub const RUN_URL: &str = "steam://rungameid/";
const STEAM: &str = "steam";
pub const PROTON_CLASS_START: &str = "steam_app_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub name: String,
    pub icon: Option<String>,
}

#[must_use]
pub fn app_id_of_class(class: &str) -> Option<&str> {
    class.strip_prefix(PROTON_CLASS_START).filter(is_app_id)
}

#[must_use]
pub fn app_id_of_shortcut(exec: &str) -> Option<&str> {
    exec.strip_prefix(STEAM)?
        .trim_start()
        .strip_prefix(RUN_URL)
        .filter(is_app_id)
}

fn is_app_id(text: &&str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

#[must_use]
pub fn cached_icon(root: &Path, app_id: &str, info: Option<&AppInfo>) -> Option<String> {
    let name = &info?.icon;
    let file = root.join(format!("appcache/librarycache/{app_id}/{name}.jpg"));
    file.is_file().then(|| file.to_string_lossy().into_owned())
}

#[must_use]
pub fn installed_game(root: &Path, app_id: &str) -> Option<Game> {
    let manifest = installed::manifest_of(root, app_id)?;
    Some(Game {
        name: manifest.name,
        icon: cached_icon(root, app_id, app_info::of_every_app(root).get(app_id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proton_window_and_a_shortcut_name_the_same_game() {
        assert_eq!(app_id_of_class("steam_app_1245620"), Some("1245620"));
        assert_eq!(
            app_id_of_shortcut("steam steam://rungameid/1245620"),
            Some("1245620")
        );
    }

    #[test]
    fn steam_itself_and_other_programs_name_no_game() {
        assert_eq!(app_id_of_class("steam"), None);
        assert_eq!(app_id_of_class("steam_app_"), None);
        assert_eq!(app_id_of_class("steam_app_default"), None);
        assert_eq!(app_id_of_shortcut("steam %U"), None);
        assert_eq!(app_id_of_shortcut("firefox steam://rungameid/70"), None);
    }
}
