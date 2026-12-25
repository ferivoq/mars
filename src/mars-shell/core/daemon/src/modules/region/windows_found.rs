use std::fs;
use std::path::Path;

use crate::util::system_root;

const BLOCK_DEVICE_RECORDS: &str = "run/udev/data";
const BLOCK_DEVICE: &str = "b";
const WINDOWS_FILE_SYSTEMS: [&str; 2] = ["E:ID_FS_TYPE=ntfs", "E:ID_FS_TYPE=BitLocker"];
const ON_USB: &str = "E:ID_BUS=usb";

#[must_use]
pub(super) fn on_an_inside_disk() -> bool {
    found_in(&system_root().join(BLOCK_DEVICE_RECORDS))
}

fn found_in(records: &Path) -> bool {
    let Ok(records) = fs::read_dir(records) else {
        return false;
    };
    records
        .filter_map(Result::ok)
        .filter(|record| {
            record
                .file_name()
                .to_string_lossy()
                .starts_with(BLOCK_DEVICE)
        })
        .filter_map(|record| fs::read_to_string(record.path()).ok())
        .any(|record| is_inside_windows(&record))
}

fn is_inside_windows(record: &str) -> bool {
    let says = |wanted: &str| record.lines().any(|line| line == wanted);
    WINDOWS_FILE_SYSTEMS.into_iter().any(says) && !says(ON_USB)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_is_an_ntfs_or_bitlocker_partition_that_is_not_on_a_usb_drive() {
        assert!(is_inside_windows("E:ID_BUS=nvme\nE:ID_FS_TYPE=ntfs\n"));
        assert!(is_inside_windows("E:ID_FS_TYPE=BitLocker\n"));
        assert!(!is_inside_windows("E:ID_BUS=usb\nE:ID_FS_TYPE=ntfs\n"));
        assert!(!is_inside_windows("E:ID_FS_TYPE=ext4\n"));
        assert!(!found_in(Path::new("/nonexistent")));
    }
}
