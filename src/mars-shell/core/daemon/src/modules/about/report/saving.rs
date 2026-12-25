use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use crate::util::free_name::numbered;
use crate::util::xdg;

const DOWNLOADS: &str = "DOWNLOAD";
const DOWNLOADS_UNDER_HOME: &str = "Downloads";
const FILE_NAME: &str = "mars-report.txt";

#[must_use]
pub(super) fn folder() -> PathBuf {
    xdg::user_dir_named(DOWNLOADS).unwrap_or_else(|| xdg::home().join(DOWNLOADS_UNDER_HOME))
}

pub(super) fn saved(folder: &Path, text: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let mut number = 1;
    loop {
        let path = if number == 1 {
            folder.join(FILE_NAME)
        } else {
            folder.join(numbered(OsStr::new(FILE_NAME), number))
        };
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                writeln!(file, "{text}")?;
                return Ok(path);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    #[test]
    fn an_earlier_report_is_never_written_over() {
        let folder = env::temp_dir().join(format!("about-report-{}", process::id()));
        let first = saved(&folder, "one").unwrap();
        let second = saved(&folder, "two").unwrap();
        let texts = [&first, &second].map(|path| fs::read_to_string(path).unwrap());
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(first, folder.join("mars-report.txt"));
        assert_eq!(second, folder.join("mars-report 2.txt"));
        assert_eq!(texts, ["one\n", "two\n"]);
    }
}
