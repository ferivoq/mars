use super::steps::PoweredBy;
use crate::modules::theme::choice::Choice;
use crate::modules::theme::settings_file::{IDLE_LID, IdleSetting};

const SLEEP: &str = "sleep";
const LOCK: &str = "lock";
const NOTHING: &str = "nothing";
pub(super) const SHUT_LIDS: Choice = Choice {
    key: IDLE_LID,
    names: &[SLEEP, LOCK, NOTHING],
    default: SLEEP,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShutAlone {
    Sleep,
    Lock,
    Nothing,
}

impl ShutAlone {
    #[must_use]
    pub(super) fn named(name: &str) -> ShutAlone {
        match name {
            LOCK => ShutAlone::Lock,
            NOTHING => ShutAlone::Nothing,
            _ => ShutAlone::Sleep,
        }
    }

    #[must_use]
    pub(super) fn saved(setting: &IdleSetting, powered_by: PoweredBy) -> ShutAlone {
        ShutAlone::named(name_in_effect(setting, powered_by))
    }
}

#[must_use]
pub(super) fn name_in_effect(setting: &IdleSetting, powered_by: PoweredBy) -> &'static str {
    let own = match powered_by {
        PoweredBy::Battery => &setting.battery_lid,
        PoweredBy::Charger => &setting.charger_lid,
    };
    SHUT_LIDS.in_effect(own.as_deref().or(setting.lid.as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lid_saved_before_the_two_sources_counts_for_both_until_one_has_its_own() {
        let setting = IdleSetting {
            lid: Some(LOCK.into()),
            charger_lid: Some(NOTHING.into()),
            ..IdleSetting::default()
        };
        assert_eq!(
            ShutAlone::saved(&setting, PoweredBy::Battery),
            ShutAlone::Lock
        );
        assert_eq!(
            ShutAlone::saved(&setting, PoweredBy::Charger),
            ShutAlone::Nothing
        );
    }

    #[test]
    fn nothing_saved_or_a_word_nobody_offers_sleeps() {
        let unknown = IdleSetting {
            battery_lid: Some("dance".into()),
            ..IdleSetting::default()
        };
        for powered_by in PoweredBy::EACH {
            assert_eq!(ShutAlone::saved(&unknown, powered_by), ShutAlone::Sleep);
        }
    }
}
