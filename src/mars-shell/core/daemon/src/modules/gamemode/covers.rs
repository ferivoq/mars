use std::fs;
use std::path::Path;
use std::path::PathBuf;

const CACHE: &str = "appcache/librarycache";
const TALLEST_FIRST: [&str; 4] = [
    "library_600x900.jpg",
    "library_capsule.jpg",
    "header.jpg",
    "library_header.jpg",
];

#[must_use]
pub(super) fn of(root: &Path, app_id: &str) -> Option<PathBuf> {
    let folder = root.join(CACHE).join(app_id);
    let mut folders = vec![folder.clone()];
    folders.extend(
        fs::read_dir(&folder)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir()),
    );
    TALLEST_FIRST.iter().find_map(|name| {
        folders
            .iter()
            .map(|folder| folder.join(name))
            .find(|file| file.is_file())
    })
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    #[test]
    fn the_tall_cover_wins_wherever_steam_put_it() {
        let root = env::temp_dir().join(format!("mars-core-covers-{}", process::id()));
        let cache = root.join(CACHE).join("70");
        fs::create_dir_all(cache.join("0a1b")).unwrap();
        assert_eq!(of(&root, "70"), None);
        assert_eq!(of(&root, "80"), None);
        fs::write(cache.join("header.jpg"), "").unwrap();
        assert_eq!(of(&root, "70"), Some(cache.join("header.jpg")));
        fs::write(cache.join("0a1b/library_capsule.jpg"), "").unwrap();
        assert_eq!(
            of(&root, "70"),
            Some(cache.join("0a1b/library_capsule.jpg"))
        );
        fs::remove_dir_all(root).unwrap();
    }
}
