use std::collections::HashMap;
use std::fs;
use std::io;
use std::net::IpAddr;
use std::net::Ipv4Addr;
use std::net::Ipv6Addr;
use std::path::Path;

use crate::util::process_name::process_name;

const TABLES: [&str; 2] = ["net/tcp", "net/tcp6"];
const LISTENING_STATE: &str = "0A";
const LOCAL_ADDRESS: usize = 1;
const STATE: usize = 3;
const OWNER: usize = 7;
const INODE: usize = 9;
const HEX: u32 = 16;
const ADDRESS_WORD_DIGITS: usize = 8;
const ARGUMENT_END: char = '\0';
const DELETED_MARK: &str = " (deleted)";
const SOCKET_LINK_START: &str = "socket:[";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Listener {
    pub(super) port: u16,
    pub(super) program: Option<String>,
    inode: u64,
}

#[cfg(test)]
impl Listener {
    #[must_use]
    pub(super) fn unnamed(port: u16) -> Listener {
        Listener {
            port,
            program: None,
            inode: port.into(),
        }
    }
}

struct Entry {
    port: u16,
    inode: u64,
    owner: u32,
}

#[must_use]
pub(super) fn listeners(proc_root: &Path, person: u32, known: &[Listener]) -> Vec<Listener> {
    let entries: Vec<Entry> = TABLES
        .iter()
        .filter_map(|table| fs::read_to_string(proc_root.join(table)).ok())
        .flat_map(|table| table.lines().filter_map(entry).collect::<Vec<_>>())
        .collect();
    let is_known = |entry: &Entry| known.iter().any(|listener| listener.inode == entry.inode);
    let programs = if entries
        .iter()
        .any(|entry| entry.owner == person && !is_known(entry))
    {
        programs_by_socket(proc_root)
    } else {
        HashMap::new()
    };
    entries
        .into_iter()
        .map(|entry| {
            let program = match known.iter().find(|one| one.inode == entry.inode) {
                Some(listener) => listener.program.clone(),
                None => programs.get(&entry.inode).cloned(),
            };
            Listener {
                port: entry.port,
                program,
                inode: entry.inode,
            }
        })
        .collect()
}

fn entry(line: &str) -> Option<Entry> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    if *fields.get(STATE)? != LISTENING_STATE {
        return None;
    }
    let (address, port) = fields.get(LOCAL_ADDRESS)?.split_once(':')?;
    if address_of(address)?.is_loopback() {
        return None;
    }
    Some(Entry {
        port: u16::from_str_radix(port, HEX).ok()?,
        inode: fields.get(INODE)?.parse().ok()?,
        owner: fields.get(OWNER)?.parse().ok()?,
    })
}

fn address_of(hex: &str) -> Option<IpAddr> {
    let bytes: Vec<u8> = hex
        .as_bytes()
        .chunks(ADDRESS_WORD_DIGITS)
        .map(|word| u32::from_str_radix(str::from_utf8(word).ok()?, HEX).ok())
        .collect::<Option<Vec<u32>>>()?
        .into_iter()
        .flat_map(u32::to_ne_bytes)
        .collect();
    if let Ok(octets) = <[u8; 4]>::try_from(bytes.as_slice()) {
        return Some(Ipv4Addr::from(octets).into());
    }
    let octets = <[u8; 16]>::try_from(bytes.as_slice()).ok()?;
    Some(Ipv6Addr::from(octets).to_canonical())
}

fn programs_by_socket(proc_root: &Path) -> HashMap<u64, String> {
    let mut programs = HashMap::new();
    let Ok(processes) = fs::read_dir(proc_root) else {
        return programs;
    };
    let pids = processes
        .filter_map(io::Result::ok)
        .filter_map(|process| process.file_name().to_str()?.parse::<u32>().ok());
    for pid in pids {
        let Ok(files) = fs::read_dir(proc_root.join(pid.to_string()).join("fd")) else {
            continue;
        };
        let sockets: Vec<u64> = files
            .filter_map(io::Result::ok)
            .filter_map(|file| socket_inode(&fs::read_link(file.path()).ok()?))
            .collect();
        if sockets.is_empty() {
            continue;
        }
        let name = program_name(proc_root, pid);
        for socket in sockets {
            programs.entry(socket).or_insert_with(|| name.clone());
        }
    }
    programs
}

fn program_name(proc_root: &Path, pid: u32) -> String {
    let name = process_name(proc_root, pid);
    let process = proc_root.join(pid.to_string());
    let command_line = fs::read_to_string(process.join("cmdline")).unwrap_or_default();
    let started_as_it = command_line
        .split(ARGUMENT_END)
        .any(|word| Path::new(word).file_name() == Some(name.as_ref()));
    if started_as_it {
        return name;
    }
    fs::read_link(process.join("exe"))
        .ok()
        .and_then(|file| Some(file.file_name()?.to_str()?.to_string()))
        .map_or(name, |file| file.trim_end_matches(DELETED_MARK).to_string())
}

fn socket_inode(target: &Path) -> Option<u64> {
    target
        .to_str()?
        .strip_prefix(SOCKET_LINK_START)?
        .strip_suffix(']')?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fmt::Write as _;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::process;

    use super::*;

    const PERSON: u32 = 1000;
    const HEADER: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";

    struct ProcFolder(PathBuf);

    impl ProcFolder {
        fn new(test: &str) -> ProcFolder {
            let folder =
                env::temp_dir().join(format!("mars-core-listening-{test}-{}", process::id()));
            if folder.exists() {
                fs::remove_dir_all(&folder).unwrap();
            }
            fs::create_dir_all(folder.join("net")).unwrap();
            ProcFolder(folder)
        }

        fn table(&self, name: &str, rows: &[(&str, &str, u32, u64)]) {
            let mut text = HEADER.to_string();
            for (local, state, owner, inode) in rows {
                writeln!(
                    text,
                    "   0: {local} 00000000:0000 {state} 00000000:00000000 00:00000000 00000000 {owner} 0 {inode} 1 0 100 0 0 10 0"
                )
                .unwrap();
            }
            fs::write(self.0.join("net").join(name), text).unwrap();
        }

        fn process(&self, pid: u32, name: &str, inode: u64) {
            let folder = self.0.join(pid.to_string());
            fs::create_dir_all(folder.join("fd")).unwrap();
            fs::write(folder.join("comm"), format!("{name}\n")).unwrap();
            symlink(format!("socket:[{inode}]"), folder.join("fd/3")).unwrap();
        }

        fn listening(&self, known: &[Listener]) -> Vec<(u16, Option<String>)> {
            listeners(&self.0, PERSON, known)
                .into_iter()
                .map(|listener| (listener.port, listener.program))
                .collect()
        }
    }

    impl Drop for ProcFolder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_program_that_renamed_itself_is_called_by_its_file() {
        let folder = ProcFolder::new("renamed");
        for (pid, name, command_line, file, called) in [
            (
                7,
                "MainThread",
                "node\0server.js\0",
                "/usr/bin/node",
                "node",
            ),
            (8, "MainThread", "", "/usr/bin/node (deleted)", "node"),
            (
                9,
                "blog",
                "/usr/bin/python3\0/opt/blog\0",
                "/usr/bin/python3.14",
                "blog",
            ),
        ] {
            folder.process(pid, name, pid.into());
            let process = folder.0.join(pid.to_string());
            fs::write(process.join("cmdline"), command_line).unwrap();
            symlink(file, process.join("exe")).unwrap();
            assert_eq!(program_name(&folder.0, pid), called);
        }
    }

    #[test]
    fn only_what_waits_beyond_this_computer_counts() {
        let proc_folder = ProcFolder::new("addresses");
        proc_folder.table(
            "tcp",
            &[
                ("00000000:0BB8", "0A", PERSON, 1),
                ("0100007F:0BB9", "0A", PERSON, 2),
                ("00000000:0BBA", "01", PERSON, 3),
            ],
        );
        proc_folder.table(
            "tcp6",
            &[
                ("00000000000000000000000000000000:0016", "0A", 0, 4),
                ("00000000000000000000000001000000:0BBB", "0A", PERSON, 5),
                ("0000000000000000FFFF00000100007F:0BBC", "0A", PERSON, 6),
            ],
        );
        proc_folder.process(42, "node", 1);

        assert_eq!(
            proc_folder.listening(&[]),
            [(3000, Some("node".to_string())), (22, None)]
        );
    }

    #[test]
    fn a_program_already_known_is_not_looked_for_again() {
        let proc_folder = ProcFolder::new("known");
        proc_folder.table("tcp", &[("00000000:0BB8", "0A", PERSON, 1)]);
        let known = [Listener {
            port: 3000,
            program: Some("node".into()),
            inode: 1,
        }];

        assert_eq!(
            proc_folder.listening(&known),
            [(3000, Some("node".to_string()))]
        );
    }

    #[test]
    fn with_no_tables_nothing_waits() {
        let proc_folder = ProcFolder::new("none");
        assert!(proc_folder.listening(&[]).is_empty());
    }
}
