use std::path::Path;

use serde_json::{Value, json};

use super::asked::{Asked, COPILOT_KEY, KB_LAYOUT, KB_OPTIONS, KB_VARIANT, SENSITIVITY, SwapAsk};
use super::catalog::{self, RULES_LIST};
use super::copilot_key::{CopilotChoice, CopilotKey};
use super::devices::Attached;
use super::hyprland::{keyboard_in_effect, run_again, sensitivity_in_effect};
use super::keyboard::{AccentKey, KeyboardAsk, Layout};
use super::letters::{letters, right_alt_is_taken_by};
use super::swapped::{Swapped, offered};
use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::{
    Entry, INPUT, INPUT_NUM_LOCK, INPUT_SWAP_ALT_SUPER, INPUT_TOUCHPAD_SENSITIVITY, InputSetting,
};
use crate::modules::theme::trial::{Mode, SettingsFiles};

type Entries = Vec<(&'static str, Entry)>;

pub(super) async fn applied(
    files: &SettingsFiles,
    attached: Option<&Attached>,
    stored: &InputSetting,
    args: &Value,
) -> Result<(), CmdError> {
    let asked = Asked::from_args(args)?;
    let parts = asked.parts();
    let keeps_touchpad_speed = asked.sets(SENSITIVITY)
        && !asked.sets(INPUT_TOUCHPAD_SENSITIVITY)
        && stored.touchpad_sensitivity.is_none()
        && attached.is_some_and(|attached| !attached.touchpads.is_empty());
    let mut entries = asked.entries;
    if keeps_touchpad_speed && let Some(now) = sensitivity_in_effect().await {
        entries.push((INPUT_TOUCHPAD_SENSITIVITY, Entry::Number(now)));
    }
    if !asked.keyboard.is_empty() {
        entries.extend(keyboard_entries(&asked.keyboard).await?);
    }
    if let Some(on) = asked.num_lock {
        entries.push((INPUT_NUM_LOCK, Entry::Flag(on)));
    }
    if let Some(swap) = asked.swap {
        entries.push(swap_entry(&swap, attached, stored)?);
    }
    if let Some(choice) = asked.copilot_key {
        entries.push(copilot_key_entry(choice).await?);
    }
    written(files, entries).await?;
    run_again(&parts).await
}

pub(super) async fn written(files: &SettingsFiles, entries: Entries) -> Result<(), CmdError> {
    let files = files.clone();
    tokio::task::spawn_blocking(move || files.written(Mode::Save, INPUT, &entries))
        .await
        .map_err(|error| CmdError::new("internal", error.to_string()))?
        .map_err(|error| CmdError::new("failed", error.to_string()))?;
    Ok(())
}

pub(super) async fn letters_of(args: &Value) -> Result<Value, CmdError> {
    let layout: Layout = serde_json::from_value(args.clone())
        .map_err(|_| CmdError::bad_request("a layout, and a variant or none".to_string()))?;
    tokio::task::spawn_blocking(move || letters(&layout))
        .await
        .map_err(|error| CmdError::new("internal", error.to_string()))?
        .map(|rows| json!({ "rows": rows }))
        .ok_or_else(|| CmdError::not_found("no such layout".to_string()))
}

fn swap_entry(
    swap: &SwapAsk,
    attached: Option<&Attached>,
    stored: &InputSetting,
) -> Result<(&'static str, Entry), CmdError> {
    let keyboard = attached
        .iter()
        .flat_map(|attached| &attached.keyboards)
        .find(|keyboard| offered(keyboard) && keyboard.key() == swap.keyboard)
        .ok_or_else(|| CmdError::not_found(format!("no keyboard {}", swap.keyboard)))?;
    let mut swapped = Swapped::stored(stored.swap_alt_super.as_deref());
    swapped.set(keyboard, swap.on);
    Ok((INPUT_SWAP_ALT_SUPER, Entry::Text(swapped.text())))
}

async fn copilot_key_entry(choice: CopilotChoice) -> Result<(&'static str, Entry), CmdError> {
    let recorded = CopilotKey::recorded().await;
    Ok((COPILOT_KEY, choice.written_for(recorded.as_ref())?))
}

async fn keyboard_entries(ask: &KeyboardAsk) -> Result<Entries, CmdError> {
    let now = keyboard_in_effect().await.ok_or_else(|| {
        CmdError::new(
            "failed",
            "asking Hyprland for the keyboard's layouts".to_string(),
        )
    })?;
    if let Some(layouts) = &ask.layouts {
        all_listed(layouts).await?;
    }
    let mut after = now.after(ask);
    if right_alt_is_taken_by(&after).await {
        if ask.accent == Some(AccentKey::RightAlt) {
            return Err(CmdError::bad_request(
                "accent_key: these layouts type letters with the right Alt".to_string(),
            ));
        }
        if ask.layouts.is_some() {
            after.keep_right_alt_for_letters();
        }
    }
    let mut entries = vec![(KB_OPTIONS, Entry::Text(after.kb_options()))];
    if ask.layouts.is_some() {
        entries.push((KB_LAYOUT, Entry::Text(after.kb_layout())));
        entries.push((KB_VARIANT, Entry::Text(after.kb_variant())));
    }
    Ok(entries)
}

async fn all_listed(layouts: &[Layout]) -> Result<(), CmdError> {
    let wanted = layouts.to_vec();
    let unlisted = tokio::task::spawn_blocking(move || {
        catalog::first_unlisted(Path::new(RULES_LIST), &wanted)
    })
    .await
    .map_err(|error| CmdError::new("internal", error.to_string()))?
    .map_err(|error| CmdError::new("failed", format!("{RULES_LIST}: {error}")))?;
    match unlisted {
        None => Ok(()),
        Some(unknown) => Err(CmdError::bad_request(format!(
            "layouts: {RULES_LIST} lists no layout {} with variant \"{}\"",
            unknown.layout, unknown.variant
        ))),
    }
}
