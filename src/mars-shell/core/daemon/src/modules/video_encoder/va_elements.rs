use std::path::PathBuf;
use std::time::Duration;

use super::child;

const INSPECT: &str = "gst-inspect-1.0";
const PLAIN_OUTPUT: &str = "--no-colors";
pub(super) const INSPECT_LIMIT: Duration = Duration::from_secs(5);
pub(super) const REGISTRY_SCAN_LIMIT: Duration = Duration::from_mins(1);
const VA_PLUGIN: &str = "va";
const ENCODER_SUFFIXES_PLAIN_THEN_LOW_POWER: [&str; 2] = ["h264enc", "h264lpenc"];
const POSTPROC_SUFFIX: &str = "postproc";
const FEATURE_NAME_END: &str = ": ";
const NODE_PROPERTY: &str = "device-path";
const DEFAULT_VALUE_START: &str = "Default: \"";
const DEFAULT_VALUE_END: char = '"';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ListedEncoder {
    pub(super) encoder: String,
    pub(super) postproc: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct VaEncoder {
    pub(super) encoder: String,
    pub(super) postproc: String,
    pub(super) node: PathBuf,
}

pub(super) async fn h264_encoders() -> Vec<VaEncoder> {
    let Some(plugin) = inspected(VA_PLUGIN, REGISTRY_SCAN_LIMIT).await else {
        return Vec::new();
    };
    let mut encoders = Vec::new();
    for listed in listed_encoders(&plugin) {
        let element = inspected(&listed.encoder, INSPECT_LIMIT).await;
        if let Some(node) = element.as_deref().and_then(node_of_element) {
            encoders.push(VaEncoder {
                encoder: listed.encoder,
                postproc: listed.postproc,
                node,
            });
        }
    }
    encoders
}

pub(super) async fn inspected(name: &str, limit: Duration) -> Option<String> {
    let arguments = vec![PLAIN_OUTPUT.into(), name.into()];
    match child::output(INSPECT, arguments, limit).await {
        Ok(output) if output.status.success() => {
            Some(String::from_utf8_lossy(&output.stdout).into_owned())
        }
        Ok(output) => {
            log::info!("video encoder: {INSPECT} {name}: {}", output.status);
            None
        }
        Err(error) => {
            log::warn!("video encoder: {INSPECT} {name}: {error}");
            None
        }
    }
}

#[must_use]
pub(super) fn listed_encoders(plugin: &str) -> Vec<ListedEncoder> {
    let features: Vec<&str> = plugin.lines().filter_map(feature_name).collect();
    let mut encoders = Vec::new();
    for suffix in ENCODER_SUFFIXES_PLAIN_THEN_LOW_POWER {
        for feature in &features {
            let Some(device) = feature.strip_suffix(suffix) else {
                continue;
            };
            let postproc = format!("{device}{POSTPROC_SUFFIX}");
            if features.contains(&postproc.as_str()) {
                encoders.push(ListedEncoder {
                    encoder: (*feature).to_string(),
                    postproc,
                });
            }
        }
    }
    encoders
}

fn feature_name(line: &str) -> Option<&str> {
    let (name, _) = line.trim_start().split_once(FEATURE_NAME_END)?;
    (!name.contains(char::is_whitespace)).then_some(name)
}

#[must_use]
pub(super) fn node_of_element(element: &str) -> Option<PathBuf> {
    let mut node_property = element
        .lines()
        .map(str::trim)
        .skip_while(|line| !names_the_node_property(line))
        .take_while(|line| !line.is_empty());
    let (_, value) = node_property.find_map(|line| line.split_once(DEFAULT_VALUE_START))?;
    Some(PathBuf::from(value.strip_suffix(DEFAULT_VALUE_END)?))
}

fn names_the_node_property(line: &str) -> bool {
    line.strip_prefix(NODE_PROPERTY)
        .is_some_and(|rest| rest.trim_start().starts_with(':'))
}
