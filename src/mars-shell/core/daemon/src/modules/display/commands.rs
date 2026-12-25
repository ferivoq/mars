use std::path::Path;

use serde_json::Value;
use serde_json::json;

use super::backlight;
use super::backlight::BacklightError;
use super::backlight::read_first;
use super::backlight::read_keyboard;
use super::boost::Boost;
use super::brightness_change::BrightnessChange;
use super::idle::IdleDim;
use super::idle::Light;
use super::monitors::ExternalMonitors;
use super::night_light::NightLight;
use super::state::read_off_the_loop;
use crate::mailbox::Cmd;
use crate::mailbox::CmdError;
use crate::module::Ctx;

pub(super) const BRIGHTNESS: &str = "display.brightness";
pub(super) const NIGHT_LIGHT_SET: &str = "display.nightlight_set";
const MONITORS_READ: &str = "display.monitors_read";
pub(super) const VERBS: [&str; 9] = [
    BRIGHTNESS,
    MONITORS_READ,
    "display.nightlight",
    NIGHT_LIGHT_SET,
    "display.nightlight_preview",
    "display.kbd",
    "display.boost",
    "display.dim",
    "display.undim",
];

pub(super) async fn off_the_loop<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, BacklightError> + Send + 'static,
) -> Result<T, CmdError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| CmdError::new("internal", e.to_string()))?
        .map_err(|e| CmdError::new("failed", e.to_string()))
}

pub(super) async fn change_brightness(
    args: &Value,
    monitors: &mut ExternalMonitors,
) -> Result<Value, CmdError> {
    let asked = BrightnessChange::asked(args)?;
    if let Some(screen) = args.get("screen").and_then(Value::as_str) {
        return monitors.change(screen, asked);
    }
    match asked {
        BrightnessChange::Set(share) => off_the_loop(move || backlight::set_share(share)).await?,
        BrightnessChange::Step(step) => off_the_loop(move || backlight::step(step)).await?,
    }
    Ok(json!({}))
}

pub(super) async fn set_keyboard(args: &Value) -> Result<Value, CmdError> {
    let level = args
        .get("level")
        .and_then(Value::as_i64)
        .filter(|level| *level >= 0)
        .ok_or_else(|| CmdError::bad_request("level: the keyboard light's step".into()))?;
    off_the_loop(move || {
        let keyboard = read_keyboard()?.ok_or(BacklightError::NoKeyboardLight)?;
        backlight::set_value(&keyboard, level)
    })
    .await?;
    Ok(json!({}))
}

pub(super) async fn dim_while_idle(
    args: &Value,
    idle: &mut IdleDim,
    runtime: &Path,
) -> Result<Value, CmdError> {
    let light = args
        .get("light")
        .and_then(Value::as_str)
        .and_then(Light::parse)
        .ok_or_else(|| CmdError::bad_request("light: screen or keyboard".into()))?;
    let Some(now) = off_the_loop(move || light.read()).await? else {
        return Ok(json!({}));
    };
    if let Some(dimmed) = idle.level_to_set(light, &now) {
        keep_levels(idle, runtime);
        off_the_loop(move || backlight::set_value(&now, dimmed)).await?;
    }
    Ok(json!({}))
}

pub(super) async fn undim(idle: &mut IdleDim, runtime: &Path) -> Value {
    let kept = idle.take_kept();
    keep_levels(idle, runtime);
    for light in kept {
        let put_back = off_the_loop(move || backlight::set_level(&light.device, light.level));
        if let Err(error) = put_back.await {
            log::warn!("display: putting a light back after idle: {}", error.msg);
        }
    }
    json!({})
}

pub(super) fn keep_levels(idle: &IdleDim, runtime: &Path) {
    if let Err(error) = idle.keep_in(runtime) {
        log::warn!("display: keeping the levels from before idle: {error}");
    }
}

pub(super) async fn boost(args: &Value, boost: &mut Boost) -> Result<Value, CmdError> {
    let on = args
        .get("on")
        .and_then(Value::as_bool)
        .ok_or_else(|| CmdError::bad_request("on: true or false".into()))?;
    let backlight = off_the_loop(read_first).await?;
    match (on, &backlight) {
        (true, Some(backlight)) => boost.up(backlight),
        (true, None) => {}
        (false, _) => boost.down(backlight.as_ref()),
    }
    Ok(json!({}))
}

pub(super) async fn take_boost_step(boost: &mut Boost) {
    let Some(value) = boost.take_step() else {
        return;
    };
    let written = off_the_loop(move || match read_first()? {
        Some(backlight) => backlight::set_value(&backlight, value),
        None => Ok(()),
    })
    .await;
    if let Err(error) = written {
        log::warn!("display: the lightbox's brightness: {}", error.msg);
    }
}

pub(super) async fn ui_went_away(ctx: &Ctx, boost: &mut Boost) {
    let ui_connected = ctx
        .hub
        .get("ui.shown")
        .is_some_and(|shown| shown["ui"] == true);
    if ui_connected || !boost.is_up() {
        return;
    }
    match off_the_loop(read_first).await {
        Ok(backlight) => boost.down(backlight.as_ref()),
        Err(error) => log::warn!("display: putting the brightness back: {}", error.msg),
    }
}

pub(super) struct Held {
    pub(super) lightbox: Boost,
    pub(super) idle: IdleDim,
    pub(super) night: NightLight,
    pub(super) monitors: ExternalMonitors,
}

impl Held {
    pub(super) async fn start(ctx: &Ctx, runtime: &Path) -> anyhow::Result<Held> {
        let held = Held {
            lightbox: Boost::default(),
            idle: IdleDim::kept_in(runtime),
            night: NightLight::start(ctx).await?,
            monitors: ExternalMonitors::start(ctx),
        };
        if ctx.acting().is_ok()
            && let Err(error) = held.night.daemon_follows(runtime).await
        {
            log::warn!("display: {}", error.msg);
        }
        Ok(held)
    }
}

pub(super) async fn answer_command(
    ctx: &Ctx,
    cmd: &Cmd,
    runtime: &Path,
    held: &mut Held,
) -> Result<Value, CmdError> {
    let verb = cmd.verb.as_str();
    if !VERBS.contains(&verb) {
        return Err(CmdError::unknown(format!("no command {verb}")));
    }
    ctx.acting()?;
    match verb {
        BRIGHTNESS => change_brightness(&cmd.args, &mut held.monitors).await,
        MONITORS_READ => {
            held.monitors.look_again();
            Ok(json!({}))
        }
        "display.nightlight" => NightLight::switch(&cmd.args, runtime).await,
        NIGHT_LIGHT_SET => held.night.set(&cmd.args, runtime).await,
        "display.nightlight_preview" => NightLight::preview(&cmd.args, runtime).await,
        "display.kbd" => set_keyboard(&cmd.args).await,
        "display.dim" => dim_while_idle(&cmd.args, &mut held.idle, runtime).await,
        "display.undim" => Ok(undim(&mut held.idle, runtime).await),
        _ => boost(&cmd.args, &mut held.lightbox).await,
    }
}

pub(super) async fn answer_and_show(
    ctx: &Ctx,
    cmd: Cmd,
    (root, runtime): (&Path, &Path),
    held: &mut Held,
) -> anyhow::Result<()> {
    let reply = answer_command(ctx, &cmd, runtime, held).await;
    if reply.is_ok() {
        show(ctx, (root, runtime), held).await?;
    }
    cmd.reply.send(reply);
    Ok(())
}

pub(super) async fn show(
    ctx: &Ctx,
    (root, runtime): (&Path, &Path),
    held: &Held,
) -> anyhow::Result<()> {
    let mut shown = read_off_the_loop(root, runtime, held.night.shown()).await?;
    shown["monitors"] = held.monitors.published();
    ctx.state("display", shown);
    Ok(())
}
