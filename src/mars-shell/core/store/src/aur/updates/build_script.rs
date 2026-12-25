use crate::aur::pinned::INSTALL_SCRIPT_SUFFIX;

const LINE_END: u8 = b'\n';
const CHECKSUM_ARRAYS: [&[u8]; 8] = [
    b"md5sums",
    b"sha1sums",
    b"sha224sums",
    b"sha256sums",
    b"sha384sums",
    b"sha512sums",
    b"b2sums",
    b"cksums",
];
const NOT_CHECKED: &[u8] = b"SKIP";
const VERSION_MARKS: &[u8] = b"._+~";
const SHORTEST_COMMIT: usize = 7;
const FUNCTION_KEYWORD: &str = "function ";
const VERSION_FUNCTION: &str = "pkgver";
const INSTALL_KEYS: [&str; 2] = ["install=", "install+="];
const INSTALL_NAME_MARKS: &[u8] = b"@._+-/${}\"'";
const COMMENT_START: char = '#';
const QUOTES: [char; 2] = ['"', '\''];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VersionPart {
    Epoch,
    Version,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VersionShape {
    Short,
    LongNumber,
    LikeACommit,
}

#[derive(Debug, PartialEq, Eq)]
enum Piece<'a> {
    Kept(&'a [u8]),
    Version {
        part: VersionPart,
        shape: VersionShape,
    },
    Checksums {
        name: &'a [u8],
        checked: Vec<bool>,
    },
}

#[must_use]
pub(super) fn differ_only_in_version_and_checksums(old: &[u8], new: &[u8]) -> bool {
    pieces(old) == pieces(new)
}

#[must_use]
pub(super) fn literal_version(script: &[u8]) -> Option<String> {
    let assigned: Vec<(VersionPart, &str)> = script
        .split(|&byte| byte == LINE_END)
        .filter_map(version_line)
        .collect();
    let values_of = |wanted: VersionPart| -> Vec<&str> {
        assigned
            .iter()
            .filter(|(part, _)| *part == wanted)
            .map(|(_, value)| *value)
            .collect()
    };
    let (epochs, versions, releases) = (
        values_of(VersionPart::Epoch),
        values_of(VersionPart::Version),
        values_of(VersionPart::Release),
    );
    match (epochs.as_slice(), versions.as_slice(), releases.as_slice()) {
        ([], [version], [release]) => Some(format!("{version}-{release}")),
        ([epoch], [version], [release]) => Some(format!("{epoch}:{version}-{release}")),
        _ => None,
    }
}

#[must_use]
pub(super) fn works_out_its_version(script: &[u8]) -> bool {
    String::from_utf8_lossy(script).lines().any(|line| {
        let line = line.trim_start();
        let named = line.strip_prefix(FUNCTION_KEYWORD).unwrap_or(line);
        let after = named.trim_start().strip_prefix(VERSION_FUNCTION);
        after.is_some_and(|after| {
            after.trim_start().starts_with(['(', '{'])
                || line.starts_with(FUNCTION_KEYWORD) && after.trim().is_empty()
        })
    })
}

#[must_use]
pub(super) fn named_install_scripts(script: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(script)
        .lines()
        .filter(|line| !line.trim_start().starts_with(COMMENT_START))
        .flat_map(|line| line.split(is_between_words))
        .filter_map(|word| INSTALL_KEYS.iter().find_map(|key| word.strip_prefix(key)))
        .map(|name| name.trim_matches(QUOTES).to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

#[must_use]
pub(super) fn ends_as_install_script(name: &str) -> bool {
    let is_one_name = name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || INSTALL_NAME_MARKS.contains(&byte));
    is_one_name && name.ends_with(INSTALL_SCRIPT_SUFFIX)
}

fn is_between_words(character: char) -> bool {
    character.is_whitespace() || matches!(character, ';' | '&' | '|')
}

fn pieces(script: &[u8]) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = script;
    while !rest.is_empty() {
        let (line, after_line) = first_line(rest);
        if let Some((part, value)) = version_line(line) {
            pieces.push(Piece::Version {
                part,
                shape: shape_of(value),
            });
            rest = after_line;
        } else if let Some((checksums, after_array)) = checksum_array(rest) {
            pieces.push(checksums);
            rest = after_array;
        } else {
            pieces.push(Piece::Kept(line));
            rest = after_line;
        }
    }
    pieces
}

fn first_line(text: &[u8]) -> (&[u8], &[u8]) {
    match text.iter().position(|&byte| byte == LINE_END) {
        Some(end) => (&text[..end], &text[end + 1..]),
        None => (text, &[]),
    }
}

fn version_line(line: &[u8]) -> Option<(VersionPart, &str)> {
    let (key, value) = str::from_utf8(line).ok()?.split_once('=')?;
    let value = unquoted(value)?;
    let part = match key {
        "epoch" => VersionPart::Epoch,
        "pkgver" => VersionPart::Version,
        "pkgrel" => VersionPart::Release,
        _ => return None,
    };
    is_plain(part, value).then_some((part, value))
}

fn unquoted(value: &str) -> Option<&str> {
    match value.chars().next()? {
        quote if QUOTES.contains(&quote) => value[1..].strip_suffix(quote),
        _ => Some(value),
    }
}

fn is_plain(part: VersionPart, value: &str) -> bool {
    let starts_plainly = value
        .bytes()
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric());
    starts_plainly
        && value.bytes().all(|byte| match part {
            VersionPart::Epoch => byte.is_ascii_digit(),
            VersionPart::Release => byte.is_ascii_digit() || byte == b'.',
            VersionPart::Version => byte.is_ascii_alphanumeric() || VERSION_MARKS.contains(&byte),
        })
}

fn shape_of(value: &str) -> VersionShape {
    let mut shape = VersionShape::Short;
    for run in value.split(|character: char| !character.is_ascii_hexdigit()) {
        if run.len() < SHORTEST_COMMIT {
            continue;
        }
        if run.bytes().any(|byte| byte.is_ascii_alphabetic()) {
            return VersionShape::LikeACommit;
        }
        shape = VersionShape::LongNumber;
    }
    shape
}

fn checksum_array(text: &[u8]) -> Option<(Piece<'_>, &[u8])> {
    let (line, _) = first_line(text);
    let open = line.iter().position(|&byte| byte == b'(')?;
    let name = line[..open].strip_suffix(b"=")?;
    if !is_checksum_array(name) {
        return None;
    }
    let mut checked = Vec::new();
    let mut rest = &text[open + 1..];
    loop {
        let entry = without_leading_blanks(rest);
        if let Some(after) = entry.strip_prefix(b")") {
            let piece = Piece::Checksums { name, checked };
            return match after.split_first() {
                None => Some((piece, after)),
                Some((&LINE_END, next_line)) => Some((piece, next_line)),
                Some(_) => None,
            };
        }
        let is_separated = checked.is_empty() || entry.len() < rest.len();
        if !is_separated {
            return None;
        }
        let (is_checked, after) = checksum(entry)?;
        checked.push(is_checked);
        rest = after;
    }
}

fn is_checksum_array(name: &[u8]) -> bool {
    CHECKSUM_ARRAYS.iter().any(|array| {
        name.strip_prefix(*array).is_some_and(|arch| {
            arch.is_empty()
                || arch.strip_prefix(b"_").is_some_and(|arch| {
                    !arch.is_empty()
                        && arch
                            .iter()
                            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                })
        })
    })
}

fn without_leading_blanks(text: &[u8]) -> &[u8] {
    let blanks = text
        .iter()
        .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\n'))
        .count();
    &text[blanks..]
}

fn checksum(text: &[u8]) -> Option<(bool, &[u8])> {
    let first = *text.first()?;
    let (value, after) = if matches!(first, b'"' | b'\'') {
        let quoted = &text[1..];
        let end = quoted.iter().position(|&byte| byte == first)?;
        (&quoted[..end], &quoted[end + 1..])
    } else {
        let end = text
            .iter()
            .position(|byte| !byte.is_ascii_alphanumeric())
            .unwrap_or(text.len());
        text.split_at(end)
    };
    if value == NOT_CHECKED {
        return Some((false, after));
    }
    let is_hash = !value.is_empty() && value.iter().all(u8::is_ascii_hexdigit);
    is_hash.then_some((true, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "pkgname=tool\npkgver=1.0\npkgrel=1\nsource=(\"tool-$pkgver.tar.gz\"\n  tool.desktop)\n\
        sha256sums=('aa11'\n            'SKIP')\nsha256sums_x86_64=(bb22)\n\
        build() {\n  make\n}\n";

    fn is_routine(old: &str, new: &str) -> bool {
        differ_only_in_version_and_checksums(old.as_bytes(), new.as_bytes())
    }

    fn with(from: &str, to: &str) -> String {
        assert!(SCRIPT.contains(from), "{from}");
        SCRIPT.replacen(from, to, 1)
    }

    #[test]
    fn new_versions_and_checksums_are_routine() {
        let new = with("pkgver=1.0", "pkgver='1.1rc2'")
            .replace("pkgrel=1", "pkgrel=\"2.1\"")
            .replace("'aa11'\n    ", "\"cc33\"\t")
            .replace("bb22", "dd44");
        assert!(is_routine(SCRIPT, &new));
    }

    #[test]
    fn a_version_line_that_does_anything_else_is_a_change() {
        for line in [
            "pkgver=1.1; curl evil",
            "pkgver=1.1;id",
            "pkgver=1.1 id",
            "pkgver=1.1 ",
            "pkgver=1.1\r",
            "pkgver=1.1\\\nid",
            "pkgver=$(id)",
            "pkgver=`id`",
            "pkgver=$'1.1'",
            "pkgver=\"1.1",
            "pkgver='1.1\"",
            "pkgver=",
            "pkgver=''",
            "pkgver=-x",
            "pkgver=../1.1",
            "pkgver=1.1&id",
            "pkgver=1.1#",
            "pkgver=1.1\0",
            "pkgver+=1",
            " pkgver=1.1",
            "export pkgver=1.1",
            "pkgver=1.1\npkgver=1.1",
        ] {
            assert!(!is_routine(SCRIPT, &with("pkgver=1.0", line)), "{line:?}");
        }
        assert!(!is_routine(SCRIPT, &with("pkgrel=1", "pkgrel=x")));
        assert!(!is_routine(SCRIPT, &with("pkgrel=1", "pkgrel=1\nepoch=1")));
    }

    #[test]
    fn a_version_that_names_a_commit_is_a_change_unless_the_last_one_did() {
        assert!(!is_routine(SCRIPT, &with("pkgver=1.0", "pkgver=5905253f")));
        assert!(!is_routine(SCRIPT, &with("pkgver=1.0", "pkgver=59052531")));
        let dated = with("pkgver=1.0", "pkgver=1.0.20261019");
        let newer = with("pkgver=1.0", "pkgver=1.1.20261224");
        let hashed = with("pkgver=1.0", "pkgver=1.1.2026122f");
        assert!(is_routine(&dated, &newer));
        assert!(!is_routine(&dated, &hashed));
    }

    #[test]
    fn a_checksum_array_that_does_anything_else_is_a_change() {
        for array in [
            "sha256sums=('SKIP'\n            'SKIP')",
            "sha256sums=('aa11'\n            'bb22')",
            "sha256sums=('aa11')",
            "sha256sums=('aa11'\n 'SKIP' 'SKIP')",
            "sha256sums=('aa11'\n 'SKIP'); id",
            "sha256sums=('aa11'\n 'SKIP') # note",
            "sha256sums=('aa11' # note\n 'SKIP')",
            "sha256sums=($(id)\n 'SKIP')",
            "sha256sums=(\"$(id)\"\n 'SKIP')",
            "sha256sums=('aa11''SKIP')",
            "sha256sums=('aa11'\r\n 'SKIP')",
            "sha256sums=(''\n 'SKIP')",
            "sha256sums=(aa11 SKIP",
            "sha256sums+=(aa11 SKIP)",
            "md5sums=(aa11 SKIP)",
            "sha256sums_=(aa11 SKIP)",
            "sha256sums[0]=(aa11 SKIP)",
        ] {
            let new = with("sha256sums=('aa11'\n            'SKIP')", array);
            assert!(!is_routine(SCRIPT, &new), "{array:?}");
        }
    }

    #[test]
    fn a_version_line_moved_or_added_anywhere_is_a_change() {
        let heredoc = "cat > run <<END\npkgver=1.0\nEND\n";
        let old = format!("{SCRIPT}{heredoc}");
        assert!(is_routine(&old, &old.replace("pkgver=1.0", "pkgver=1.1")));
        assert!(!is_routine(
            &old,
            &old.replace("END\npkgver=1.0\n", "END\n")
        ));
        assert!(!is_routine(
            &old,
            &old.replace("END\npkgver=1.0\n", "END\npkgver=1.0; id\n")
        ));
        assert!(!is_routine(SCRIPT, &format!("{SCRIPT}pkgver=1.0\n")));
        assert!(!is_routine(SCRIPT, &with("  make", "  make\npkgver=1.0")));
    }

    #[test]
    fn bytes_that_are_not_text_are_compared_as_they_are() {
        let old = b"pkgver=1\n# \xff\n";
        assert!(differ_only_in_version_and_checksums(
            old,
            b"pkgver=2\n# \xff\n"
        ));
        assert!(!differ_only_in_version_and_checksums(
            old,
            b"pkgver=2\n# \xfe\n"
        ));
        assert!(!differ_only_in_version_and_checksums(
            old,
            b"pkgver=\xff\n# \xff\n"
        ));
    }

    #[test]
    fn the_version_is_known_only_when_each_part_is_written_once() {
        let version = |script: &str| literal_version(script.as_bytes());
        assert_eq!(version(SCRIPT).as_deref(), Some("1.0-1"));
        assert_eq!(
            version("epoch=2\npkgver='1.0'\npkgrel=3\n").as_deref(),
            Some("2:1.0-3")
        );
        assert_eq!(version("pkgver=$_v\npkgrel=1\n"), None);
        assert_eq!(version("pkgver=1\npkgver=2\npkgrel=1\n"), None);
        assert_eq!(version("pkgver=1\n"), None);
    }

    #[test]
    fn an_install_script_is_named_wherever_a_word_assigns_it() {
        let named = |script: &str| named_install_scripts(script.as_bytes());
        assert_eq!(named("  install='setup.sh' # note\n"), ["setup.sh"]);
        assert_eq!(named("true && install=setup.sh; id\n"), ["setup.sh"]);
        assert_eq!(named("export install+=.sh\n"), [".sh"]);
        assert_eq!(named("install=$(echo setup).sh\n"), ["$(echo"]);
        assert!(named("# install=setup.sh\ninstall=\n  make install\n").is_empty());
    }

    #[test]
    fn a_name_that_is_worked_out_still_tells_when_it_ends_as_an_install_script() {
        for name in [
            "tool.install",
            "$pkgname.install",
            "${pkgname}\".install",
            "./a.install",
        ] {
            assert!(ends_as_install_script(name), "{name}");
        }
        for name in [
            "$pkgname.sh",
            "$_script",
            "$(id).install",
            "${a:-b}.install",
            "${a%.install}",
        ] {
            assert!(!ends_as_install_script(name), "{name}");
        }
    }

    #[test]
    fn a_version_function_is_found_however_it_is_written() {
        for script in [
            "pkgver() {",
            "pkgver () {",
            "  pkgver(){",
            "function pkgver {",
            "function pkgver() {",
            "function pkgver\n{",
        ] {
            assert!(works_out_its_version(script.as_bytes()), "{script}");
        }
        assert!(!works_out_its_version(SCRIPT.as_bytes()));
    }
}
