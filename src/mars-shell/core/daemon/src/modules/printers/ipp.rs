use serde_json::{Map, Value};

const GROUP_TAG: &str = "group-tag";
const OPERATION_GROUP: &str = "operation-attributes-tag";

#[derive(Debug, Default)]
pub(super) struct Group(Map<String, Value>);

impl Group {
    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.values(name).next().and_then(Value::as_str)
    }

    pub(super) fn number(&self, name: &str) -> Option<i64> {
        self.values(name).next().and_then(Value::as_i64)
    }

    pub(super) fn texts(&self, name: &str) -> Vec<&str> {
        self.values(name).filter_map(Value::as_str).collect()
    }

    pub(super) fn values(&self, name: &str) -> impl Iterator<Item = &Value> {
        let value = self.0.get(name);
        let listed = value.and_then(Value::as_array);
        let single = value.filter(|value| !value.is_array());
        listed.into_iter().flatten().chain(single)
    }
}

pub(super) fn response_groups(report: &str) -> Vec<Group> {
    let mut lines = report.lines().map(str::trim);
    let mut groups: Vec<Group> = Vec::new();
    while let Some(line) = lines.next() {
        let Some((name, value)) = attribute(line, &mut lines) else {
            continue;
        };
        let starts_a_group = name == GROUP_TAG
            || groups
                .last()
                .is_none_or(|group| group.0.contains_key(&name));
        if starts_a_group {
            groups.push(Group::default());
        }
        if let Some(group) = groups.last_mut() {
            group.0.insert(name, value);
        }
    }
    groups.retain(|group| group.text(GROUP_TAG) != Some(OPERATION_GROUP));
    groups
}

fn attribute<'a>(
    line: &'a str,
    following: &mut impl Iterator<Item = &'a str>,
) -> Option<(String, Value)> {
    let (quoted, first) = line.split_once("\": ")?;
    let name = quoted.strip_prefix('"')?;
    let mut written = first.to_string();
    if first == "[" {
        for item in following.by_ref() {
            written.push_str(item);
            if item.starts_with(']') {
                break;
            }
        }
    }
    let value = serde_json::from_str(written.trim_end_matches(',')).ok()?;
    Some((name.to_string(), value))
}
