use super::choice::Choice;
use super::commands::failed;
use super::picture::Picture;
use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::{
    CAMERA, CAMERA_CAMERAS, CAMERA_ORDER, CAMERA_PRESETS, CameraSetting, Entry,
};
use crate::modules::theme::trial::{Mode, SettingsFiles};

#[derive(Clone)]
pub(super) struct TableWrite {
    pub table: &'static str,
    pub entries: Vec<(String, Entry)>,
}

pub(super) fn camera_write(camera: &str, choice: &Choice) -> TableWrite {
    TableWrite {
        table: CAMERA_CAMERAS,
        entries: vec![(camera.to_string(), choice.entry())],
    }
}

#[must_use]
pub(super) fn camera_table_write(entries: Vec<(String, Entry)>) -> TableWrite {
    TableWrite {
        table: CAMERA,
        entries,
    }
}

pub(super) fn order_write(order: Vec<String>) -> TableWrite {
    camera_table_write(vec![(CAMERA_ORDER.to_string(), Entry::Texts(order))])
}

pub(super) fn picture_entry(picture: &Picture) -> Entry {
    Entry::Integers(picture.values())
}

pub(super) fn own_preset_write(name: &str, entry: Entry) -> TableWrite {
    TableWrite {
        table: CAMERA_PRESETS,
        entries: vec![(name.to_string(), entry)],
    }
}

pub(super) fn cameras_written(writes: &[TableWrite]) -> Vec<String> {
    writes
        .iter()
        .filter(|write| write.table == CAMERA_CAMERAS)
        .flat_map(|write| write.entries.iter().map(|(camera, _)| camera.clone()))
        .collect()
}

pub(super) fn files_written(
    files: &SettingsFiles,
    writes: &[TableWrite],
) -> Result<CameraSetting, CmdError> {
    let mut settings = None;
    for write in writes {
        let entries: Vec<(&str, Entry)> = write
            .entries
            .iter()
            .map(|(key, entry)| (key.as_str(), entry.clone()))
            .collect();
        let written = files.written(Mode::Save, write.table, &entries);
        settings = Some(written.map_err(|error| failed(&error))?);
    }
    Ok(settings.expect("every command writes a table").camera)
}
