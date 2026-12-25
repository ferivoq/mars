use std::io;
use std::path::{Path, PathBuf};

use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

use crate::util::system_root;

const DEVICE: &str = "dev/rfkill";
const TYPE_BLUETOOTH: u8 = 2;
const CHANGE_ALL: u8 = 3;
const UNBLOCK_EVERY_BLUETOOTH_RADIO: [u8; 8] = [0, 0, 0, 0, TYPE_BLUETOOTH, CHANGE_ALL, 0, 0];

pub(super) fn device() -> PathBuf {
    system_root().join(DEVICE)
}

pub(super) async fn lift(device: &Path) -> io::Result<()> {
    let mut radios = OpenOptions::new().write(true).open(device).await?;
    radios.write_all(&UNBLOCK_EVERY_BLUETOOTH_RADIO).await?;
    radios.flush().await
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::process;

    use super::*;

    #[tokio::test]
    async fn lifting_the_block_unblocks_every_bluetooth_radio_and_no_other_kind() {
        let device = env::temp_dir().join(format!("mars-rfkill-{}", process::id()));
        fs::write(&device, []).unwrap();
        lift(&device).await.unwrap();
        let written = fs::read(&device).unwrap();
        fs::remove_file(&device).unwrap();
        assert_eq!(written, [0, 0, 0, 0, 2, 3, 0, 0]);
    }

    #[tokio::test]
    async fn a_computer_without_radio_switches_says_so_and_gets_no_file() {
        let device = env::temp_dir().join(format!("mars-no-rfkill-{}", process::id()));
        assert!(lift(&device).await.is_err());
        assert!(!device.exists());
    }
}
