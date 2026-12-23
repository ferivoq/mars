use std::collections::HashMap;
use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

use crate::pacman::LocalPackage;

const BUILT_FILE: &str = "/var/lib/mars-store/built";
const BUILT_FILE_OVERRIDE: &str = "MARS_STORE_BUILT";

#[derive(Debug, Default)]
pub(super) struct BuiltRecords {
    by_package: HashMap<String, BuiltRecord>,
}

#[derive(Debug, PartialEq, Eq)]
struct BuiltRecord {
    version: String,
    build_date: u64,
    commit: String,
}

impl BuiltRecords {
    #[must_use]
    pub(super) fn read() -> BuiltRecords {
        let path = env::var_os(BUILT_FILE_OVERRIDE)
            .map_or_else(|| PathBuf::from(BUILT_FILE), PathBuf::from);
        match fs::read_to_string(&path) {
            Ok(text) => BuiltRecords::parsed(&text),
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    log::warn!("reading {}: {error}", path.display());
                }
                BuiltRecords::default()
            }
        }
    }

    #[must_use]
    pub(super) fn parsed(text: &str) -> BuiltRecords {
        BuiltRecords {
            by_package: text.lines().filter_map(record).collect(),
        }
    }

    #[must_use]
    pub(super) fn commit_of(&self, installed: &LocalPackage<'_>) -> Option<&str> {
        self.by_package
            .get(installed.name)
            .filter(|record| {
                record.version == installed.version
                    && Some(record.build_date) == installed.build_date
            })
            .map(|record| record.commit.as_str())
    }
}

fn record(line: &str) -> Option<(String, BuiltRecord)> {
    let mut fields = line.split(' ');
    let (package, version, build_date) = (fields.next()?, fields.next()?, fields.next()?);
    let (_base, commit) = (fields.next()?, fields.next()?);
    let record = BuiltRecord {
        version: version.to_string(),
        build_date: build_date.parse().ok()?,
        commit: commit.to_string(),
    };
    Some((package.to_string(), record))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pacman::PackageDbs;

    const COMMIT: &str = "1111111111111111111111111111111111111111";

    fn commit_of(version: &str, build_date: u64) -> Option<String> {
        let records = BuiltRecords::parsed(&format!(
            "damaged\ntool 1.0-1 1794117000 tool {COMMIT}\nlib 1.0-1 soon lib {COMMIT}\n"
        ));
        let desc = format!("%NAME%\ntool\n\n%VERSION%\n{version}\n\n%BUILDDATE%\n{build_date}\n\n");
        let dbs = PackageDbs::of_descs(&[("tool", desc.as_str())], &[]);
        let installed = dbs.installed("tool").unwrap();
        records.commit_of(&installed).map(String::from)
    }

    #[test]
    fn a_record_counts_only_for_the_very_build_that_is_installed() {
        assert_eq!(commit_of("1.0-1", 1_794_117_000).as_deref(), Some(COMMIT));
        assert_eq!(commit_of("1.0-1", 1_794_117_001), None);
        assert_eq!(commit_of("1.1-1", 1_794_117_000), None);
    }
}
