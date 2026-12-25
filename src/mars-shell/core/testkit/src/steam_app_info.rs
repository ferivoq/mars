const MAGIC_WITH_KEY_TABLE: u32 = 0x0756_4429;
const SHARD_MAGIC: u32 = 0x0756_442a;
const RECORD_HEADER_BYTES: usize = 60;
const HASH_BYTES: usize = 20;
const SHARD_SUMMARY_BYTES: usize = 90;
const SHARD_COUNT: u32 = 256;
const SHARD_CHECKSUM_BYTES: usize = 8;
const SECTION: u8 = 0;
const TEXT: u8 = 1;
const INT32: u8 = 2;
const SECTION_END: u8 = 8;
const HEADER_BYTES: usize = 16;
const RECORDS_END_BYTES: usize = 4;

#[derive(Clone, Copy)]
pub struct App<'text> {
    id: u32,
    kind: &'text str,
    icon: &'text str,
    systems: &'text str,
    tools: &'text [Tool<'text>],
}

#[derive(Clone, Copy)]
pub struct Tool<'text> {
    pub key: &'text str,
    pub app_id: u32,
    pub name: &'text str,
    pub runs: &'text str,
}

impl<'text> App<'text> {
    #[must_use]
    pub const fn new(id: u32, kind: &'text str, icon: &'text str) -> App<'text> {
        App {
            id,
            kind,
            icon,
            systems: "windows",
            tools: &[],
        }
    }

    #[must_use]
    pub const fn for_systems(self, systems: &'text str) -> App<'text> {
        App { systems, ..self }
    }

    #[must_use]
    pub const fn offering(self, tools: &'text [Tool<'text>]) -> App<'text> {
        App { tools, ..self }
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).expect("a file of a few apps")
}

#[derive(Default)]
struct Keys(Vec<String>);

impl Keys {
    fn index(&mut self, name: &str) -> [u8; 4] {
        let index = self.0.iter().position(|known| known == name);
        let index = index.unwrap_or_else(|| {
            self.0.push(name.to_string());
            self.0.len() - 1
        });
        count(index).to_le_bytes()
    }

    fn section(&mut self, name: &str, inside: impl FnOnce(&mut Keys) -> Vec<u8>) -> Vec<u8> {
        let mut bytes = vec![SECTION];
        bytes.extend(self.index(name));
        bytes.extend(inside(self));
        bytes.push(SECTION_END);
        bytes
    }

    fn text(&mut self, name: &str, value: &str) -> Vec<u8> {
        let mut bytes = vec![TEXT];
        bytes.extend(self.index(name));
        bytes.extend(value.as_bytes());
        bytes.push(0);
        bytes
    }

    fn int32(&mut self, name: &str, value: u32) -> Vec<u8> {
        let mut bytes = vec![INT32];
        bytes.extend(self.index(name));
        bytes.extend(value.to_le_bytes());
        bytes
    }

    fn table(&self) -> Vec<u8> {
        let terminated = |name: &String| [name.as_bytes(), &[0]].concat();
        self.0.iter().flat_map(terminated).collect()
    }
}

fn tool_values(tool: &Tool<'_>, keys: &mut Keys) -> Vec<u8> {
    keys.section(tool.key, |keys| {
        [
            keys.int32("appid", tool.app_id),
            keys.text("display_name", tool.name),
            keys.text("from_oslist", tool.runs),
        ]
        .concat()
    })
}

fn values(app: &App<'_>, keys: &mut Keys) -> Vec<u8> {
    let mut bytes = keys.section("appinfo", |keys| {
        let mut inside = keys.int32("appid", app.id);
        inside.extend(keys.section("common", |keys| {
            [
                keys.text("type", app.kind),
                keys.text("icon", app.icon),
                keys.text("oslist", app.systems),
            ]
            .concat()
        }));
        inside.extend(keys.section("extended", |keys| {
            keys.section("compat_tools", |keys| {
                app.tools
                    .iter()
                    .flat_map(|tool| tool_values(tool, keys))
                    .collect()
            })
        }));
        inside
    });
    bytes.push(SECTION_END);
    bytes
}

fn record(app: &App<'_>, keys: &mut Keys) -> Vec<u8> {
    let values = values(app, keys);
    let mut bytes = app.id.to_le_bytes().to_vec();
    bytes.extend(count(RECORD_HEADER_BYTES + values.len()).to_le_bytes());
    bytes.extend([0; RECORD_HEADER_BYTES]);
    bytes.extend(values);
    bytes
}

#[must_use]
pub fn encoded(apps: &[App<'_>]) -> Vec<u8> {
    let mut keys = Keys::default();
    let records: Vec<u8> = apps.iter().flat_map(|app| record(app, &mut keys)).collect();
    let table_at = count(HEADER_BYTES + records.len() + RECORDS_END_BYTES);
    let mut bytes = MAGIC_WITH_KEY_TABLE.to_le_bytes().to_vec();
    bytes.extend(1_u32.to_le_bytes());
    bytes.extend(u64::from(table_at).to_le_bytes());
    bytes.extend(records);
    bytes.extend(0_u32.to_le_bytes());
    bytes.extend(count(keys.0.len()).to_le_bytes());
    bytes.extend(keys.table());
    bytes
}

#[must_use]
pub fn encoded_shard(apps: &[App<'_>]) -> Vec<u8> {
    let mut keys = Keys::default();
    let mut index = Vec::new();
    let mut data = Vec::new();
    for app in apps {
        let values = values(app, &mut keys);
        for number in [
            app.id,
            count(data.len()),
            count(HASH_BYTES + values.len()),
            count(SHARD_SUMMARY_BYTES),
        ] {
            index.extend(number.to_le_bytes());
        }
        index.extend([0; SHARD_SUMMARY_BYTES]);
        data.extend([0; HASH_BYTES]);
        data.extend(values);
    }
    let table = keys.table();
    let mut bytes = Vec::new();
    for number in [
        SHARD_MAGIC,
        1,
        0,
        SHARD_COUNT,
        count(apps.len()),
        count(index.len()),
        count(keys.0.len()),
        count(table.len()),
        count(data.len()),
    ] {
        bytes.extend(number.to_le_bytes());
    }
    bytes.extend([0; SHARD_CHECKSUM_BYTES]);
    bytes.extend(index);
    bytes.extend(table);
    bytes.extend(data);
    bytes
}
