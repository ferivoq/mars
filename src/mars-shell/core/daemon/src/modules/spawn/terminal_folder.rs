use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::fs::Access;

use crate::mailbox::CmdError;

const ANSWERS_WITHIN: Duration = Duration::from_secs(2);

pub(super) async fn check_opens(folder: PathBuf) -> Result<(), CmdError> {
    let checking = tokio::task::spawn_blocking(move || opens(&folder));
    tokio::time::timeout(ANSWERS_WITHIN, checking)
        .await
        .map_err(|_| CmdError::unavailable("This folder isn't answering".to_string()))?
        .map_err(|error| CmdError::new("failed", error.to_string()))?
}

fn opens(folder: &Path) -> Result<(), CmdError> {
    let gone = || CmdError::not_found("This folder isn't there any more".into());
    let closed = || CmdError::new("failed", "You can't open this folder".to_string());
    match fs::metadata(folder) {
        Ok(metadata) if !metadata.is_dir() => return Err(gone()),
        Ok(_) => {}
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Err(gone());
        }
        Err(_) => return Err(closed()),
    }
    rustix::fs::access(folder, Access::EXEC_OK).map_err(|_| closed())
}

#[must_use]
pub(super) fn read_whole_by_the_chooser(folder: &Path) -> Option<&str> {
    folder
        .to_str()
        .filter(|text| !text.contains('\n') && !text.ends_with('='))
}
