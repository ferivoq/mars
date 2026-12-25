use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::app_info;
use super::app_info::AppInfo;
use super::binary_values::Reader;

const MAGIC: u32 = 0x0756_442a;
const FIELDS_BEFORE_APP_COUNT: usize = 12;
const HEADER_BYTES: usize = 44;
const HASH_BYTES: usize = 20;

struct IndexEntry {
    app_id: u32,
    data_offset: usize,
}

#[must_use]
pub(super) fn of_every_app(folder: &Path) -> HashMap<String, AppInfo> {
    let Ok(listing) = fs::read_dir(folder) else {
        return HashMap::new();
    };
    listing
        .flatten()
        .filter_map(|file| apps(&fs::read(file.path()).ok()?))
        .flatten()
        .collect()
}

fn apps(bytes: &[u8]) -> Option<HashMap<String, AppInfo>> {
    let mut header = Reader::starting_at(bytes, 0);
    if header.u32()? != MAGIC {
        return None;
    }
    header.take(FIELDS_BEFORE_APP_COUNT)?;
    let app_count = header.index()?;
    let index_bytes = header.index()?;
    let _key_count = header.u32()?;
    let key_bytes = header.index()?;
    let mut start = Reader::starting_at(bytes, HEADER_BYTES);
    let index = index_entries(start.take(index_bytes)?, app_count)?;
    let keys = key_names(start.take(key_bytes)?)?;
    let data = HEADER_BYTES + index_bytes + key_bytes;
    let known = index.into_iter().filter_map(|entry| {
        let values = data
            .checked_add(entry.data_offset)?
            .checked_add(HASH_BYTES)?;
        let info = app_info::of_values(Reader::starting_at(bytes, values), &keys)?;
        Some((entry.app_id.to_string(), info))
    });
    Some(known.collect())
}

fn index_entries(bytes: &[u8], count: usize) -> Option<Vec<IndexEntry>> {
    let mut entries = Reader::starting_at(bytes, 0);
    (0..count)
        .map(|_| {
            let app_id = entries.u32()?;
            let data_offset = entries.index()?;
            let _data_bytes = entries.u32()?;
            let summary_bytes = entries.index()?;
            entries.take(summary_bytes)?;
            Some(IndexEntry {
                app_id,
                data_offset,
            })
        })
        .collect()
}

fn key_names(bytes: &[u8]) -> Option<Vec<String>> {
    let mut table = Reader::starting_at(bytes, 0);
    let mut names = Vec::new();
    while !table.is_at_the_end() {
        names.push(table.text()?);
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use mars_core_testkit::steam_app_info::App;
    use mars_core_testkit::steam_app_info::encoded_shard;

    use super::*;

    const APPS: [App; 2] = [
        App::new(70, "Game", "aa11"),
        App::new(1_493_710, "Tool", "bb22"),
    ];

    #[test]
    fn each_app_of_a_shard_has_its_kind_and_icon() {
        let found = apps(&encoded_shard(&APPS)).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found["70"].kind, "Game");
        assert_eq!(found["70"].icon, "aa11");
        assert_eq!(found["1493710"].kind, "Tool");
    }

    #[test]
    fn a_shard_of_another_version_or_cut_short_names_no_apps() {
        let whole = encoded_shard(&APPS);
        let mut newer = whole.clone();
        newer[0] = 0x2b;
        assert_eq!(apps(&newer), None);
        assert_eq!(apps(&whole[..HEADER_BYTES + 8]), None);
    }
}
