const HOME: &str = "/home/<user>/";
const HOMES: [&str; 2] = [HOME, "~/"];
const DRIVES: [&str; 3] = ["/run/media/", "/media/", "/mnt/"];
const DRIVE_UNIT: &str = "run-media-";
const WEB: &str = "://";
const FILE: &str = "file";
const LEFT_OUT: &str = "…";
const SETTINGS_FOLDERS_KEPT: usize = 3;
const LONGEST_FILE_ENDING: usize = 5;

#[must_use]
pub(super) fn shortened(text: &str) -> String {
    let mut shortened = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((mark, at)) = next_mark(rest) {
        let (before, after) = rest.split_at(at + mark.len());
        shortened.push_str(before);
        if mark == WEB && before[..at].ends_with(FILE) {
            rest = after;
            continue;
        }
        let quote = before[..at]
            .chars()
            .next_back()
            .filter(|character| "\"'`‘“".contains(*character));
        let end = if [WEB, DRIVE_UNIT].contains(&mark) {
            word_end(after)
        } else {
            path_end(after, quote)
        };
        let (path, after_path) = after.split_at(end);
        if HOMES.contains(&mark) && path.starts_with('.') {
            shortened.push_str(&settings_path(path));
        } else if !path.is_empty() {
            shortened.push_str(LEFT_OUT);
        }
        rest = after_path;
    }
    shortened.push_str(rest);
    shortened
}

fn next_mark(text: &str) -> Option<(&'static str, usize)> {
    HOMES
        .into_iter()
        .chain(DRIVES)
        .chain([DRIVE_UNIT, WEB])
        .filter_map(|mark| Some((mark, text.find(mark)?)))
        .min_by_key(|(_, at)| *at)
}

fn word_end(text: &str) -> usize {
    let mut opened = Vec::new();
    text.char_indices()
        .find(|(_, character)| match character {
            '<' | '[' => {
                opened.push(*character);
                false
            }
            '>' => opened.pop_if(|bracket| *bracket == '<').is_none(),
            ']' => opened.pop_if(|bracket| *bracket == '[').is_none(),
            character => character.is_whitespace() || "\"'`)".contains(*character),
        })
        .map_or(text.len(), |(at, _)| at)
}

fn path_end(text: &str, quote: Option<char>) -> usize {
    let closing = match quote {
        Some('‘') => Some('’'),
        Some('“') => Some('”'),
        quote => quote,
    };
    closing
        .and_then(|closing| closing_quote(text, closing))
        .unwrap_or_else(|| unquoted_end(text))
}

fn closing_quote(text: &str, closing: char) -> Option<usize> {
    text.match_indices(closing).map(|(at, _)| at).find(|at| {
        let after = text[at + closing.len_utf8()..].chars().next();
        !after.is_some_and(char::is_alphanumeric)
    })
}

fn unquoted_end(text: &str) -> usize {
    text.match_indices(": ")
        .map(|(at, _)| at)
        .find(|at| {
            let said = &text[at + 2..];
            !is_a_file_name(said.split(": ").next().unwrap_or(said))
        })
        .unwrap_or(text.len())
}

fn is_a_file_name(text: &str) -> bool {
    text.trim_end_matches(':')
        .rsplit_once('.')
        .is_some_and(|(name, ending)| {
            !name.is_empty()
                && (2..=LONGEST_FILE_ENDING).contains(&ending.len())
                && ending.bytes().all(|byte| byte.is_ascii_alphanumeric())
                && ending.bytes().any(|byte| byte.is_ascii_alphabetic())
        })
}

fn settings_path(path: &str) -> String {
    let folders: Vec<&str> = path.split('/').collect();
    let kept = folders
        .iter()
        .take(SETTINGS_FOLDERS_KEPT)
        .take_while(|folder| !folder.contains(char::is_whitespace))
        .count();
    if kept == folders.len() {
        return path.to_string();
    }
    let mut shown = folders[..kept].to_vec();
    shown.push(LEFT_OUT);
    shown.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_persons_files_and_addresses_are_not_spelled_out() {
        for (said, shown) in [
            (
                "cannot open /home/<user>/Documents/Divorce letter.odt: No such file",
                "cannot open /home/<user>/…: No such file",
            ),
            (
                "open '/home/<user>/Tax 2024/a: b.pdf' failed",
                "open '/home/<user>/…' failed",
            ),
            (
                "failed to load https://cloud.example.org/s/abc?x=1, giving up",
                "failed to load https://… giving up",
            ),
            (
                "mount /run/media/<user>/BACKUP DISK: busy",
                "mount /run/media/…: busy",
            ),
            ("reading ~/Pictures/me.jpg", "reading ~/…"),
            (
                "cannot open file:///home/<user>/Divorce letter.odt: gone",
                "cannot open file:///home/<user>/…: gone",
            ),
            (
                "unable to connect to ipp://<ip>:631/printers/Alices_Office",
                "unable to connect to ipp://…",
            ),
            (
                "GET http://[<ip>]:8080/secret (from <http://<host>/x>) failed",
                "GET http://… (from <http://…>) failed",
            ),
            (
                "open '/home/<user>/Bob's divorce.odt' failed",
                "open '/home/<user>/…' failed",
            ),
            (
                "play /home/<user>/Music/Artist: Song.flac: no codec",
                "play /home/<user>/…: no codec",
            ),
            (
                "run-media-<user>-BACKUP.mount: Mount process exited",
                "run-media-… Mount process exited",
            ),
        ] {
            assert_eq!(shortened(said), shown);
        }
    }

    #[test]
    fn a_settings_file_keeps_enough_to_find_it() {
        for (said, shown) in [
            (
                "bad line in /home/<user>/.config/hypr/user.lua: 12",
                "bad line in /home/<user>/.config/hypr/user.lua: 12",
            ),
            (
                "stat /home/<user>/.local/share/Trash/files/Secret plan.odt",
                "stat /home/<user>/.local/share/Trash/…",
            ),
            (
                "moving /home/<user>/.x to ~/Secret plan.odt",
                "moving /home/<user>/…",
            ),
            (
                "open /home/<user>/.Private diary.txt",
                "open /home/<user>/…",
            ),
        ] {
            assert_eq!(shortened(said), shown);
        }
    }

    #[test]
    fn a_system_path_stays_whole() {
        let said = "/usr/lib/mars/bin/tool: /home/<user>/ and /etc/fstab";
        assert_eq!(shortened(said), "/usr/lib/mars/bin/tool: /home/<user>/…");
        for said in [
            "/etc/fstab line 3",
            "file:///usr/share/mars/qml/About.qml:12:5: TypeError",
        ] {
            assert_eq!(shortened(said), said);
        }
    }
}
