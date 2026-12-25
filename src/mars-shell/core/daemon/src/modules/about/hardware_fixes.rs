use std::fs;
use std::path::Path;

use toml_edit::DocumentMut;

use crate::util::sysfs;

const MARKERS: &str = "usr/lib/mars/hw/fixes";
const TABLE: &str = "hw";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareFix {
    pub id: String,
    pub part: String,
    pub summary: String,
}

#[must_use]
pub fn installed(root: &Path, share: &Path) -> Vec<HardwareFix> {
    sysfs::sorted_entries(&root.join(MARKERS))
        .iter()
        .filter_map(|marker| marker.file_name()?.to_str())
        .filter_map(|id| fix(share, id))
        .collect()
}

fn fix(share: &Path, id: &str) -> Option<HardwareFix> {
    let file = share.join(TABLE).join(format!("{id}.toml"));
    let table: DocumentMut = fs::read_to_string(&file)
        .map_err(|error| log::info!("{}: {error}", file.display()))
        .ok()?
        .parse()
        .map_err(|error| log::warn!("{}: {error}", file.display()))
        .ok()?;
    let words = |key: &str| Some(table.get(key)?.as_str()?.to_string());
    Some(HardwareFix {
        id: id.to_string(),
        part: words("part")?,
        summary: words("summary")?,
    })
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    #[test]
    fn only_a_fix_that_is_installed_and_has_its_words_is_listed() {
        let root = env::temp_dir().join(format!("about-fixes-{}", process::id()));
        let share = root.join("prefix/share/mars");
        let markers = root.join(MARKERS);
        fs::create_dir_all(&markers).unwrap();
        fs::create_dir_all(share.join(TABLE)).unwrap();
        for id in ["speakers", "gone-from-the-table", "wordless", "camera"] {
            fs::write(markers.join(id), "").unwrap();
        }
        for (id, text) in [
            (
                "speakers",
                "part = \"Speakers\"\nsummary = \"They play.\"\n",
            ),
            ("camera", "part = \"Camera\"\nsummary = \"It works.\"\n"),
            ("wordless", "name = \"An older fix\"\n"),
            (
                "not-installed",
                "part = \"Wi-Fi\"\nsummary = \"It works.\"\n",
            ),
        ] {
            fs::write(share.join(TABLE).join(format!("{id}.toml")), text).unwrap();
        }
        let listed: Vec<String> = installed(&root, &share)
            .into_iter()
            .map(|fix| format!("{}: {} {}", fix.id, fix.part, fix.summary))
            .collect();
        let without_markers = installed(&root.join("elsewhere"), &share);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            listed,
            ["camera: Camera It works.", "speakers: Speakers They play."]
        );
        assert!(without_markers.is_empty());
    }
}
