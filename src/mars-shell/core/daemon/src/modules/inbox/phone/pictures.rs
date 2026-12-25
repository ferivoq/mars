use std::collections::HashSet;

#[derive(Debug, Default)]
pub(in super::super) struct Pictures {
    linked: bool,
    stamp: u64,
    asked: HashSet<(String, String)>,
}

impl Pictures {
    pub(in super::super) fn phone_is(&mut self, linked: bool, stamp: u64) -> bool {
        let came_back = linked && !self.linked;
        if came_back || self.stamp != stamp {
            self.asked.clear();
        }
        self.linked = linked;
        self.stamp = stamp;
        came_back
    }

    pub(in super::super) fn ask_once(&mut self, id: &str, hash: &str, path: &str) -> bool {
        if !self.linked || id.is_empty() || hash.is_empty() || !path.is_empty() {
            return false;
        }
        self.asked.insert((id.to_string(), hash.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linked() -> Pictures {
        let mut pictures = Pictures::default();
        assert!(pictures.phone_is(true, 1));
        pictures
    }

    #[test]
    fn a_picture_is_asked_once_per_hash_and_never_once_on_disk() {
        let mut pictures = linked();
        assert!(!pictures.ask_once("1", "", ""));
        assert!(!pictures.ask_once("1", "aa", "/p/1.jpg"));
        assert!(pictures.ask_once("1", "aa", ""));
        assert!(!pictures.ask_once("1", "aa", ""));
        assert!(pictures.ask_once("1", "bb", ""));
        assert!(pictures.ask_once("2", "aa", ""));
    }

    #[test]
    fn a_phone_that_is_away_is_not_asked_and_is_asked_once_it_is_back() {
        let mut pictures = linked();
        assert!(pictures.ask_once("1", "aa", ""));
        assert!(!pictures.phone_is(false, 1));
        assert!(!pictures.ask_once("2", "bb", ""));
        assert!(pictures.phone_is(true, 1));
        assert!(pictures.ask_once("1", "aa", ""));
        assert!(pictures.ask_once("2", "bb", ""));
    }

    #[test]
    fn a_picture_still_missing_is_asked_again_only_when_the_stamp_moves() {
        let mut pictures = linked();
        assert!(pictures.ask_once("1", "aa", ""));
        assert!(!pictures.phone_is(true, 1));
        assert!(!pictures.ask_once("1", "aa", ""));
        assert!(!pictures.phone_is(true, 2));
        assert!(pictures.ask_once("1", "aa", ""));
    }
}
