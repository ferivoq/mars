use std::collections::BTreeMap;

use super::flag::Flag;
use super::knob::Knob;
use super::picture::Picture;
use super::snapshot::{CameraKind, is_builtin_key};
use crate::modules::theme::settings_file::{
    CAMERA_FPS, CAMERA_PRESET, CAMERA_VALUES, CameraChoice, Entry,
};

const FORGOTTEN_PRESET: &str = "";
const FULL_SPEED_FPS: i64 = 30;
const LOW_LIGHT_FPS: i64 = 15;
const LOW_LIGHT_LEAST_SHADOWS: i64 = 60;
const LOW_LIGHT_DENOISE: i64 = 100;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Choice {
    pub preset: Option<String>,
    pub picture: Picture,
    pub flags: BTreeMap<Flag, bool>,
}

impl Choice {
    #[must_use]
    pub(super) fn from_setting(camera: &str, choice: &CameraChoice) -> Choice {
        let mut flags: BTreeMap<Flag, bool> = Flag::ALL
            .into_iter()
            .filter_map(|flag| Some((flag, *choice.flags.get(flag.key())?)))
            .collect();
        let mut picture = Picture::from_numbers(&choice.values);
        if is_builtin_key(camera) {
            picture = picture.with_old_exposure(&choice.values);
            if choice.fps == Some(LOW_LIGHT_FPS) {
                flags.entry(Flag::LowLight).or_insert(true);
            }
        }
        Choice {
            preset: choice.preset.clone(),
            picture,
            flags,
        }
    }

    #[must_use]
    pub(super) fn with_preset_forgotten(self) -> Choice {
        Choice {
            preset: Some(FORGOTTEN_PRESET.to_string()),
            ..self
        }
    }

    #[must_use]
    pub(super) fn flag(&self, flag: Flag, kind: CameraKind) -> bool {
        self.flags
            .get(&flag)
            .copied()
            .unwrap_or_else(|| flag.unchosen(kind))
    }

    #[must_use]
    fn stored(&self, flag: Flag) -> Option<bool> {
        self.flags.get(&flag).copied().or(flag.cores_default())
    }

    #[must_use]
    pub(super) fn entry(&self) -> Entry {
        let preset = self.preset.clone().map_or(Entry::Absent, Entry::Text);
        let mut table = vec![
            (CAMERA_PRESET.to_string(), preset),
            (CAMERA_FPS.to_string(), Entry::Absent),
            (
                CAMERA_VALUES.to_string(),
                Entry::Integers(self.picture.values()),
            ),
        ];
        table.extend(Flag::ALL.into_iter().map(|flag| {
            (
                flag.key().to_string(),
                self.stored(flag).map_or(Entry::Absent, Entry::Flag),
            )
        }));
        Entry::Table(table)
    }

    fn low_light_runs(&self) -> bool {
        self.stored(Flag::LowLight) == Some(true) && self.stored(Flag::Effects) != Some(false)
    }

    fn numbers_sent(&self) -> Vec<(&'static str, i64)> {
        let mut picture = self.picture;
        let (denoise, fps) = if self.low_light_runs() {
            let shadows = picture.value(Knob::Shadows).max(LOW_LIGHT_LEAST_SHADOWS);
            picture.set(Knob::Shadows, shadows);
            (LOW_LIGHT_DENOISE, LOW_LIGHT_FPS)
        } else {
            (0, FULL_SPEED_FPS)
        };
        Knob::ALL
            .into_iter()
            .map(|knob| (knob.key(), picture.value(knob)))
            .chain([("exposure", 0), ("denoise", denoise), ("fps", fps)])
            .collect()
    }

    #[must_use]
    pub(super) fn set_request(&self, camera: &str) -> String {
        let mut fields = vec!["set".to_string(), camera.to_string()];
        fields.extend(
            self.numbers_sent()
                .into_iter()
                .map(|(key, value)| format!("{key}={value}")),
        );
        fields.extend(Flag::THE_SERVICES.into_iter().filter_map(|flag| {
            let on = self.stored(flag)?;
            Some(format!("{}={}", flag.key(), i64::from(on)))
        }));
        fields.join("\t")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILTIN: &str = "acpi:OVTI02E1:00";
    const WEBCAM: &str = "usb:046d:0825:A1";

    fn flags(chosen: &[(&str, bool)]) -> BTreeMap<String, bool> {
        chosen
            .iter()
            .map(|(key, on)| ((*key).to_string(), *on))
            .collect()
    }

    #[test]
    fn the_request_carries_every_value_then_mirror_effects_and_framing_when_chosen() {
        let choice = Choice::from_setting(
            BUILTIN,
            &CameraChoice {
                values: BTreeMap::from([("warmth".into(), 30)]),
                flags: flags(&[("framing", true), ("mirror", true), ("effects", false)]),
                ..CameraChoice::default()
            },
        );
        assert_eq!(
            choice.set_request("usb:046d:0825:A1"),
            "set\tusb:046d:0825:A1\tshadows=0\twarmth=30\tsaturation=100\tcontrast=100\t\
             brightness=0\tskin=0\tsharpness=0\texposure=0\tdenoise=0\tfps=30\tmirror=1\t\
             effects=0\tframing=1"
        );
        let unchosen = Choice::default().set_request("acpi:OVTI02E1:00");
        assert!(unchosen.ends_with("\tfps=30\tmirror=0"), "{unchosen}");
    }

    #[test]
    fn low_light_lifts_shadows_averages_grain_and_slows_the_frames_while_effects_are_on() {
        let request = |shadows: i64, chosen: &[(&str, bool)]| {
            Choice::from_setting(
                BUILTIN,
                &CameraChoice {
                    values: BTreeMap::from([("shadows".into(), shadows)]),
                    flags: flags(chosen),
                    ..CameraChoice::default()
                },
            )
            .set_request("usb:1")
        };
        let lit = request(0, &[("low_light", true)]);
        assert!(lit.contains("\tshadows=60\t"), "{lit}");
        assert!(lit.contains("\tdenoise=100\tfps=15\t"), "{lit}");
        assert!(!lit.contains("low_light"), "the service has no such word");
        assert!(request(80, &[("low_light", true)]).contains("\tshadows=80\t"));
        let off = request(0, &[("low_light", true), ("effects", false)]);
        assert!(off.contains("\tdenoise=0\tfps=30\t"), "{off}");
    }

    #[test]
    fn an_old_slow_frame_rate_becomes_low_light_until_it_is_chosen() {
        let slow = |chosen: &[(&str, bool)]| CameraChoice {
            fps: Some(15),
            flags: flags(chosen),
            ..CameraChoice::default()
        };
        let low_light = |camera: &str, choice: &CameraChoice| {
            Choice::from_setting(camera, choice).flag(Flag::LowLight, CameraKind::Builtin)
        };
        assert!(low_light(BUILTIN, &slow(&[])));
        assert!(!low_light(BUILTIN, &slow(&[("low_light", false)])));
        assert!(!low_light(BUILTIN, &CameraChoice::default()));
        assert!(!low_light(WEBCAM, &slow(&[])));
    }

    #[test]
    fn an_old_exposure_changes_only_the_camera_it_worked_on() {
        let brightness = |camera: &str| {
            let choice = CameraChoice {
                values: BTreeMap::from([("exposure".into(), 2)]),
                ..CameraChoice::default()
            };
            let picture = Choice::from_setting(camera, &choice).picture;
            picture.value(Knob::Brightness)
        };
        assert_eq!(brightness(BUILTIN), 20);
        assert_eq!(brightness(WEBCAM), 0);
    }

    #[test]
    fn an_unchosen_flag_reads_as_the_services_default_for_the_kind() {
        let choice = Choice::from_setting(
            BUILTIN,
            &CameraChoice {
                flags: flags(&[("framing", false)]),
                ..CameraChoice::default()
            },
        );
        assert!(choice.flag(Flag::Effects, CameraKind::Builtin));
        assert!(choice.flag(Flag::Effects, CameraKind::Link));
        assert!(!choice.flag(Flag::Effects, CameraKind::Usb));
        assert!(!choice.flag(Flag::Framing, CameraKind::Builtin));
        assert!(!choice.flag(Flag::Mirror, CameraKind::Builtin));
        let unchosen = Choice::default();
        assert!(unchosen.flag(Flag::Framing, CameraKind::Builtin));
        assert!(!unchosen.flag(Flag::Framing, CameraKind::Link));
        assert!(!unchosen.flag(Flag::Framing, CameraKind::Usb));
        assert!(!choice.flag(Flag::Mirror, CameraKind::Usb));
    }
}
