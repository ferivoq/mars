use std::collections::BTreeMap;

use serde::Deserialize;
use serde::Serialize;

use crate::zone_names::ZoneNames;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogKeyboard {
    pub layout: String,
    #[serde(default)]
    pub variant: String,
    pub name: String,
    pub console_keymap: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogZone {
    pub id: String,
    pub country_code: String,
    #[serde(default)]
    pub names: ZoneNames,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogTheme {
    pub id: String,
    pub name: String,
    pub dark: bool,
    pub colors: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<String>,
}
