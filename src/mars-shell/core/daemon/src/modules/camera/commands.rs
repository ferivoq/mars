use std::fmt::Display;

use serde_json::{Map, Value, json};
use tokio::task;

use super::choice::Choice;
use super::control::{self, ControlError};
use super::finishing::Capturing;
use super::flag::Flag;
use super::knob::Knob;
use super::picture::Picture;
use super::presets::{self, BUILT_IN_NAMES};
use super::requests::Asked;
use super::runner::Runner;
use super::table_write::{
    TableWrite, camera_write, cameras_written, files_written, order_write, own_preset_write,
    picture_entry,
};
use crate::args;
use crate::mailbox::{Cmd, CmdError};
use crate::modules::theme::settings_file::{CAMERA_CAMERAS, CAMERA_PRESETS, Entry};
use crate::util::named_presets::PresetError;

pub(super) const VALUES_ARG: &str = "values";
const NAME_ARG: &str = "name";
const TO_ARG: &str = "to";
const KEY_ARG: &str = "key";
pub(super) const ON_ARG: &str = "on";
pub(super) const KEEP_ARG: &str = "keep";

#[derive(Clone, Copy)]
enum Verb {
    Set,
    Preset,
    Save,
    Update,
    Rename,
    Forget,
    Undo,
    Select,
    Switch,
    Snap,
    Record,
}

impl Verb {
    fn named(verb: &str) -> Option<Verb> {
        Some(match verb {
            "camera.set" => Verb::Set,
            "camera.preset" => Verb::Preset,
            "camera.save" => Verb::Save,
            "camera.update" => Verb::Update,
            "camera.rename" => Verb::Rename,
            "camera.forget" => Verb::Forget,
            "camera.undo" => Verb::Undo,
            "camera.select" => Verb::Select,
            "camera.switch" => Verb::Switch,
            "camera.snap" => Verb::Snap,
            "camera.record" => Verb::Record,
            _ => return None,
        })
    }

    fn changes_the_picture(self) -> bool {
        matches!(self, Verb::Set | Verb::Preset | Verb::Undo)
    }
}

pub(super) enum Answer {
    Now(Value),
    Later { asked: AskedLater, request: String },
    Capturing(Capturing),
}

pub(super) enum AskedLater {
    Select(String),
    Switch,
}

pub(super) fn set_args_beside_values() -> impl Iterator<Item = &'static str> {
    Flag::ALL.into_iter().map(Flag::key)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "rounded and clamped to the knob's range first"
)]
fn knob_value(knob: Knob, number: f64) -> i64 {
    let range = knob.range();
    number.round().clamp(range.min as f64, range.max as f64) as i64
}

fn changed_values(picture: &mut Picture, values: &Map<String, Value>) -> Result<(), CmdError> {
    for (key, value) in values {
        let knob =
            Knob::named(key).ok_or_else(|| CmdError::bad_request(format!("no value {key}")))?;
        let number = value
            .as_f64()
            .ok_or_else(|| CmdError::bad_request(format!("{key}: a number")))?;
        picture.set(knob, knob_value(knob, number));
    }
    Ok(())
}

impl Runner {
    pub(super) async fn command(&mut self, cmd: Cmd) {
        match self.answer(&cmd).await {
            Ok(Answer::Now(value)) => cmd.reply.send(Ok(value)),
            Ok(Answer::Later { asked, request }) => {
                let asked = match asked {
                    AskedLater::Select(camera) => Asked::Select {
                        camera,
                        reply: cmd.reply,
                    },
                    AskedLater::Switch => Asked::Switch { reply: cmd.reply },
                };
                self.requests.ask(asked, request);
            }
            Ok(Answer::Capturing(capturing)) => self.finishing.run(cmd.reply, capturing),
            Err(error) => cmd.reply.send(Err(error)),
        }
    }

    async fn answer(&mut self, cmd: &Cmd) -> Result<Answer, CmdError> {
        let verb = Verb::named(&cmd.verb)
            .ok_or_else(|| CmdError::unknown(format!("no command {}", cmd.verb)))?;
        self.ctx.acting()?;
        let args = &cmd.args;
        let loses_something = match verb {
            Verb::Update | Verb::Forget => true,
            Verb::Preset => self.selected_is_edited(),
            _ => false,
        };
        let writes = match verb {
            Verb::Snap => return self.snapped().await.map(Answer::Capturing),
            Verb::Record => return self.recorded(args).await,
            Verb::Switch => return switched(args),
            Verb::Select => return self.select(args),
            Verb::Set => self.set(args),
            Verb::Preset => self.preset(args),
            Verb::Save => self.save(args),
            Verb::Update => self.update(args),
            Verb::Rename => self.rename(args),
            Verb::Forget => self.forget(args),
            Verb::Undo => self
                .undo
                .clone()
                .ok_or_else(|| PresetError::NothingToUndo.into()),
        }?;
        let undo = loses_something.then(|| self.writes_back(&writes));
        let cameras = cameras_written(&writes);
        self.written(writes).await?;
        self.undo = undo;
        self.publish();
        if verb.changes_the_picture() {
            self.choices_pushed_to(&cameras);
        }
        Ok(Answer::Now(json!({})))
    }

    fn edited_camera(&self) -> Result<(String, Choice), CmdError> {
        let camera = self
            .selected()
            .ok_or_else(|| CmdError::unavailable("there's no camera".into()))?;
        Ok((camera.key.clone(), self.choice_of(&camera.key)))
    }

    fn set(&self, args: &Value) -> Result<Vec<TableWrite>, CmdError> {
        let values = args.get(VALUES_ARG);
        if values.is_none() && set_args_beside_values().all(|arg| args.get(arg).is_none()) {
            let beside: Vec<&str> = set_args_beside_values().collect();
            return Err(CmdError::bad_request(format!(
                "one of {VALUES_ARG}, {}",
                beside.join(", ")
            )));
        }
        let (camera, mut choice) = self.edited_camera()?;
        for flag in Flag::ALL {
            if args.get(flag.key()).is_some() {
                choice.flags.insert(flag, args::flag(args, flag.key())?);
            }
        }
        if let Some(values) = values {
            let values = values
                .as_object()
                .ok_or_else(|| CmdError::bad_request(format!("{VALUES_ARG}: an object")))?;
            changed_values(&mut choice.picture, values)?;
        }
        Ok(vec![camera_write(&camera, &choice)])
    }

    fn selected_is_edited(&self) -> bool {
        self.selected()
            .is_some_and(|camera| self.shown_preset(&self.choice_of(&camera.key)).edited)
    }

    fn preset(&self, args: &Value) -> Result<Vec<TableWrite>, CmdError> {
        let name = args::text(args, NAME_ARG)?;
        let (preset, picture) = presets::every_preset(&self.own_presets)
            .into_iter()
            .find(|(preset, _)| preset == name)
            .ok_or_else(|| CmdError::not_found(format!("no preset {name}")))?;
        let (camera, mut choice) = self.edited_camera()?;
        choice.picture = picture;
        choice.preset = Some(preset);
        Ok(vec![camera_write(&camera, &choice)])
    }

    fn save(&self, args: &Value) -> Result<Vec<TableWrite>, CmdError> {
        let (camera, mut choice) = self.edited_camera()?;
        let mut own = self.own_presets.clone();
        let name = own.save(args::text(args, NAME_ARG)?, &BUILT_IN_NAMES, choice.picture)?;
        choice.preset = Some(name.clone());
        Ok(vec![
            own_preset_write(&name, picture_entry(&choice.picture)),
            order_write(own.names()),
            camera_write(&camera, &choice),
        ])
    }

    fn update(&self, args: &Value) -> Result<Vec<TableWrite>, CmdError> {
        let name = args::text(args, NAME_ARG)?;
        let (camera, mut choice) = self.edited_camera()?;
        self.own_presets.clone().update(name, choice.picture)?;
        choice.preset = Some(name.to_string());
        Ok(vec![
            own_preset_write(name, picture_entry(&choice.picture)),
            camera_write(&camera, &choice),
        ])
    }

    fn rename(&self, args: &Value) -> Result<Vec<TableWrite>, CmdError> {
        let name = args::text(args, NAME_ARG)?;
        let mut own = self.own_presets.clone();
        let renamed = own.rename(name, args::text(args, TO_ARG)?, &BUILT_IN_NAMES)?;
        let entry = own.get(&renamed).map_or(Entry::Absent, picture_entry);
        let mut writes = vec![
            TableWrite {
                table: CAMERA_PRESETS,
                entries: vec![(name.to_string(), Entry::Absent), (renamed.clone(), entry)],
            },
            order_write(own.names()),
        ];
        writes.extend(self.cameras_following(name, |choice| Choice {
            preset: Some(renamed.clone()),
            ..choice
        }));
        Ok(writes)
    }

    fn forget(&self, args: &Value) -> Result<Vec<TableWrite>, CmdError> {
        let name = args::text(args, NAME_ARG)?;
        let mut own = self.own_presets.clone();
        own.forget(name)?;
        let mut writes = vec![
            own_preset_write(name, Entry::Absent),
            order_write(own.names()),
        ];
        writes.extend(self.cameras_following(name, Choice::with_preset_forgotten));
        Ok(writes)
    }

    fn writes_back(&self, writes: &[TableWrite]) -> Vec<TableWrite> {
        writes
            .iter()
            .map(|write| TableWrite {
                table: write.table,
                entries: write
                    .entries
                    .iter()
                    .map(|(key, _)| (key.clone(), self.entry_now(write.table, key)))
                    .collect(),
            })
            .collect()
    }

    fn entry_now(&self, table: &str, key: &str) -> Entry {
        match table {
            CAMERA_PRESETS => self
                .setting
                .presets
                .get(key)
                .map_or(Entry::Absent, |numbers| {
                    Entry::Integers(numbers.clone().into_iter().collect())
                }),
            CAMERA_CAMERAS => self.choice_of(key).entry(),
            _ => Entry::Texts(self.setting.order.clone()),
        }
    }

    fn cameras_following(
        &self,
        preset: &str,
        now: impl Fn(Choice) -> Choice,
    ) -> Option<TableWrite> {
        let entries: Vec<(String, Entry)> = self
            .setting
            .cameras
            .iter()
            .filter(|(_, stored)| stored.preset.as_deref() == Some(preset))
            .map(|(camera, stored)| {
                let followed = now(Choice::from_setting(camera, stored));
                (camera.clone(), followed.entry())
            })
            .collect();
        (!entries.is_empty()).then_some(TableWrite {
            table: CAMERA_CAMERAS,
            entries,
        })
    }

    fn select(&self, args: &Value) -> Result<Answer, CmdError> {
        let camera = args::text(args, KEY_ARG)?;
        if self.snapshot.camera(camera).is_none() {
            return Err(CmdError::not_found(format!("no camera {camera}")));
        }
        Ok(Answer::Later {
            asked: AskedLater::Select(camera.to_string()),
            request: control::select_request(camera),
        })
    }

    fn choices_pushed_to(&mut self, cameras: &[String]) {
        for camera in cameras {
            if self.snapshot.camera(camera).is_some() {
                self.choice_pushed(camera);
            }
        }
    }

    pub(super) async fn written(&mut self, writes: Vec<TableWrite>) -> Result<(), CmdError> {
        let files = self.files.clone();
        let setting = task::spawn_blocking(move || files_written(&files, &writes))
            .await
            .map_err(|error| CmdError::new("internal", error.to_string()))??;
        self.take_setting(setting);
        Ok(())
    }
}

fn switched(args: &Value) -> Result<Answer, CmdError> {
    let on = args::flag(args, ON_ARG)?;
    Ok(Answer::Later {
        asked: AskedLater::Switch,
        request: control::switch_request(on),
    })
}

#[must_use]
pub(super) fn failed(error: &dyn Display) -> CmdError {
    CmdError::new("failed", error.to_string())
}

#[must_use]
pub(super) fn refusal(error: &ControlError) -> CmdError {
    match error {
        ControlError::Unreachable(_) => CmdError::unavailable(error.to_string()),
        _ => failed(error),
    }
}
