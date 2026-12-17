use serde_json::{Value, json};

use super::players::{Player, Status};
use super::watcher::{WAVE_TOPIC, Watcher};
use super::wave::Levels;
use crate::mailbox::CmdError;

const BEAT_EVENT: &str = "media.beat";
const BEAT_CHANNEL: &str = "media.now";

impl Watcher {
    pub(super) async fn music_wallpaper_asked(&mut self, args: &Value) -> Result<Value, CmdError> {
        let on = args
            .get("on")
            .and_then(Value::as_bool)
            .ok_or_else(|| CmdError::bad_request("on: true or false".into()))?;
        self.music_wallpaper = if on {
            let player = self
                .players
                .current()
                .filter(still_playing)
                .ok_or_else(|| CmdError::not_found("nothing is playing".into()))?;
            Some(player.instance)
        } else {
            None
        };
        self.publish().await;
        Ok(json!({}))
    }

    pub(super) fn music_wallpaper_ends_with(&mut self, current: Option<&Player>) {
        let same_song_on = |instance: &String| {
            current.is_some_and(|player| player.instance == *instance && still_playing(player))
        };
        if !self.music_wallpaper.as_ref().is_some_and(same_song_on) {
            self.music_wallpaper = None;
        }
    }

    pub(super) fn levels_heard(&mut self, levels: Levels) {
        self.ctx.val(WAVE_TOPIC, json!(levels));
        let Some(pace) = self.wave.pace().filter(|_| self.music_wallpaper.is_some()) else {
            return;
        };
        if let Some(strength) = self.beats.heard(&levels, pace.frame_secs()) {
            self.ctx
                .event(BEAT_CHANNEL, BEAT_EVENT, json!({ "strength": strength }));
        }
    }
}

fn still_playing(player: &Player) -> bool {
    player.status != Status::Stopped
}
