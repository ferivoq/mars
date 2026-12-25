use std::io;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use mars_link_proto::DirectGroup;
use serde::Deserialize;
use serde::Serialize;

use crate::state_files::read_json;
use crate::state_files::write_private_json;

const GROUP_FILE: &str = "group.json";
const NAME_PREFIX: &str = "DIRECT-";
const HOSTNAME_NAME_PREFIX: &str = "DIRECT-ml-";
const PASSPHRASE_BYTES: usize = 18;

#[derive(Serialize, Deserialize)]
struct StoredGroup {
    name: String,
    passphrase: String,
}

impl StoredGroup {
    fn tells_hostname(&self) -> bool {
        self.name.starts_with(HOSTNAME_NAME_PREFIX)
    }
}

impl From<StoredGroup> for DirectGroup {
    fn from(stored: StoredGroup) -> Self {
        Self {
            name: stored.name,
            passphrase: stored.passphrase,
        }
    }
}

pub(crate) fn load_or_create(state_dir: &Path) -> io::Result<DirectGroup> {
    let path = state_dir.join(GROUP_FILE);
    let passphrase = match read_json::<StoredGroup>(&path)? {
        Some(stored) if stored.tells_hostname() => stored.passphrase,
        Some(stored) => return Ok(stored.into()),
        None => random_passphrase()?,
    };
    let group = StoredGroup {
        name: random_name()?,
        passphrase,
    };
    write_private_json(&path, &group)?;
    Ok(group.into())
}

fn random_name() -> io::Result<String> {
    let random = getrandom::u64().map_err(io::Error::other)?;
    Ok(format!("{NAME_PREFIX}{random:016x}"))
}

fn random_passphrase() -> io::Result<String> {
    let mut secret = [0; PASSPHRASE_BYTES];
    getrandom::fill(&mut secret).map_err(io::Error::other)?;
    Ok(URL_SAFE_NO_PAD.encode(secret))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    struct StateDir(PathBuf);

    impl StateDir {
        fn new(test: &str) -> Self {
            let process = std::process::id();
            let path = std::env::temp_dir().join(format!("mars-link-group-{test}-{process}"));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for StateDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn assert_random_name(name: &str) {
        let random = name.strip_prefix(NAME_PREFIX).unwrap();
        assert_eq!(random.len(), 16);
        assert!(random.chars().all(|digit| digit.is_ascii_hexdigit()));
    }

    #[test]
    fn a_new_group_has_a_random_name_and_keeps_it() {
        let dir = StateDir::new("new");
        let made = load_or_create(&dir.0).unwrap();
        assert_random_name(&made.name);
        assert_eq!(load_or_create(&dir.0).unwrap(), made);

        let other = StateDir::new("other");
        assert_ne!(load_or_create(&other.0).unwrap().name, made.name);
    }

    #[test]
    fn a_group_named_after_the_hostname_is_renamed_once_and_keeps_its_passphrase() {
        let dir = StateDir::new("renamed");
        let named_after_host = StoredGroup {
            name: "DIRECT-ml-laptop".to_owned(),
            passphrase: "kept passphrase".to_owned(),
        };
        write_private_json(&dir.0.join(GROUP_FILE), &named_after_host).unwrap();

        let renamed = load_or_create(&dir.0).unwrap();
        assert_random_name(&renamed.name);
        assert_eq!(renamed.passphrase, "kept passphrase");
        assert_eq!(load_or_create(&dir.0).unwrap(), renamed);
    }
}
