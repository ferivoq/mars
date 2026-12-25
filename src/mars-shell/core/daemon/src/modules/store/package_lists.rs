use std::path::Path;

use tokio::process::Command;

use crate::module::Ctx;
use crate::util::{installed_package, system_root};

const DOWNLOAD_UNIT: &str = "mars-store-lists.service";

pub(super) fn download_missing(ctx: &Ctx) {
    if ctx.acting().is_err() || !ctx.reaches_the_session() {
        return;
    }
    ctx.spawn(async {
        match tokio::task::spawn_blocking(one_is_missing).await {
            Ok(true) => start_download().await,
            Ok(false) => {}
            Err(error) => log::warn!("looking for pacman's package lists: {error}"),
        }
    });
}

fn one_is_missing() -> bool {
    let sync_folder =
        installed_package::pacman_database(&system_root()).join(mars_pacman::SYNC_FOLDER);
    match mars_pacman::configured_repos() {
        Ok(repos) => lacks_one_of(&sync_folder, &repos),
        Err(error) => {
            log::warn!("reading pacman's repositories: {error}");
            false
        }
    }
}

fn lacks_one_of(sync_folder: &Path, repos: &[String]) -> bool {
    repos
        .iter()
        .any(|repo| !mars_pacman::db_file(sync_folder, repo).exists())
}

async fn start_download() {
    let started = Command::new("systemctl")
        .args(["start", "--no-block", "--no-ask-password", DOWNLOAD_UNIT])
        .output()
        .await;
    match started {
        Ok(out) if out.status.success() => {}
        Ok(out) => log::warn!(
            "{DOWNLOAD_UNIT}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ),
        Err(error) => log::warn!("{DOWNLOAD_UNIT}: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::lacks_one_of;

    #[test]
    fn a_list_is_missing_until_every_repo_has_one() {
        let folder =
            std::env::temp_dir().join(format!("mars-package-lists-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a scratch folder");
        let repos = ["mars".to_string(), "core".to_string()];
        assert!(lacks_one_of(&folder, &repos));
        fs::write(folder.join("mars.db"), "").expect("a list");
        assert!(lacks_one_of(&folder, &repos));
        fs::write(folder.join("core.db"), "").expect("a list");
        assert!(!lacks_one_of(&folder, &repos));
        fs::remove_dir_all(&folder).expect("the scratch folder goes");
    }
}
