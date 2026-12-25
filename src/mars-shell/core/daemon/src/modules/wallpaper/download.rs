use std::path::Path;
use std::time::Duration;

use crate::mailbox::CmdError;
use mars_fetch::download::{self, DownloadError};
pub(super) use mars_wallpaper_collections::MAX_PICTURE_BYTES;

pub(super) async fn downloaded(url: &str, into: &Path) -> Result<(), CmdError> {
    download::downloaded(url, into, MAX_PICTURE_BYTES)
        .await
        .map_err(|error| told(&error))
}

pub(super) async fn downloaded_within(
    url: &str,
    into: &Path,
    within: Duration,
) -> Result<(), CmdError> {
    download::downloaded_within(url, into, MAX_PICTURE_BYTES, within)
        .await
        .map_err(|error| told(&error))
}

fn told(error: &DownloadError) -> CmdError {
    match error {
        DownloadError::TooLarge(_) => CmdError::new("failed", "The picture is over 40 MB".into()),
        DownloadError::Offline => CmdError::unreachable(
            "Couldn't reach the server for this picture. Check your internet connection.".into(),
        ),
        DownloadError::Failed => CmdError::new("failed", "Couldn't download the picture".into()),
    }
}
