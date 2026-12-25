use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use tokio::fs;

use super::tools;
use crate::util::xdg;

const AT_MOST_BYTES: &str = "1048576";
const WIDEST: u32 = 1024;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub(super) async fn of(offered: &[&str]) -> Option<PathBuf> {
    let address = offered
        .iter()
        .rev()
        .find(|address| address.starts_with("https://") || address.starts_with("http://"))?;
    let mut hasher = DefaultHasher::new();
    address.hash(&mut hasher);
    let folder = xdg::cache().join("mars/printers");
    let kept = folder.join(format!("{:016x}.png", hasher.finish()));
    if fs::try_exists(&kept).await.unwrap_or(false) {
        return Some(kept);
    }
    fs::create_dir_all(&folder).await.ok()?;
    let arriving = kept.with_extension("part");
    let target = arriving.to_str()?;
    let args = [
        "--silent",
        "--fail",
        "--insecure",
        "--globoff",
        "--proto",
        "=http,https",
        "--max-filesize",
        AT_MOST_BYTES,
        "--max-time",
        "5",
        "--output",
        target,
        address,
    ];
    tools::text("curl", &args, tools::DEVICE_WITHIN)
        .await
        .ok()?;
    let bytes = fs::read(&arriving).await.ok()?;
    if !shows_safely(&bytes) {
        fs::remove_file(&arriving).await.ok()?;
        return None;
    }
    fs::rename(&arriving, &kept).await.ok()?;
    Some(kept)
}

fn shows_safely(bytes: &[u8]) -> bool {
    let side = |at: usize| {
        let field = bytes.get(at..at + 4)?;
        field.try_into().ok().map(u32::from_be_bytes)
    };
    bytes.starts_with(PNG_SIGNATURE)
        && [side(16), side(20)]
            .iter()
            .all(|side| side.is_some_and(|side| (1..=WIDEST).contains(&side)))
}
