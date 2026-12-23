use std::io;

use serde_json::{Value, json};

use super::asked::in_hundredths;
use super::copilot_key::CopilotKeyUse;
use super::keyboard::Keyboard;
use crate::mailbox::CmdError;
use crate::modules::hypr::socket;

const KEYMAP_FILE: &str = "input.lua";
const FEEL_FILE: &str = "input-feel.lua";
const COPILOT_KEY_FILE: &str = "copilot-key.lua";
const SENSITIVITY_DEFAULT: &str = "return mars_input_defaults.sensitivity";
const SCROLL_SPEED_DEFAULT: &str = "return mars_input_defaults.scroll_speed";
const COPILOT_KEY_IN_USE: &str = "local key = mars_copilot_key \
    if not key or not key.recorded then return 'none' end \
    local plugin = hl.plugin and hl.plugin.mars_copilot \
    local said, status = pcall(function() return plugin.status() end) \
    local rewrites = said and type(status) == 'table' and status.rewriting == true \
    return table.concat({ key.choice, key.wanted, key.default, tostring(key.holds), \
    tostring(key.installed), tostring(rewrites) }, ' ')";
const DEVICES_QUERY: &str = "devices";
const TOUCHPAD_WORD: &str = "touchpad";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Keymap,
    Feel,
    CopilotKey,
}

impl Part {
    fn file(self) -> &'static str {
        match self {
            Part::Keymap => KEYMAP_FILE,
            Part::Feel => FEEL_FILE,
            Part::CopilotKey => COPILOT_KEY_FILE,
        }
    }
}

#[derive(Clone, Copy)]
struct HyprOption {
    name: &'static str,
    kind: &'static str,
}

const KB_LAYOUT_OPTION: HyprOption = HyprOption {
    name: "input:kb_layout",
    kind: "str",
};
const KB_VARIANT_OPTION: HyprOption = HyprOption {
    name: "input:kb_variant",
    kind: "str",
};
const KB_OPTIONS_OPTION: HyprOption = HyprOption {
    name: "input:kb_options",
    kind: "str",
};
const REPEAT_RATE_OPTION: HyprOption = HyprOption {
    name: "input:repeat_rate",
    kind: "int",
};
const REPEAT_DELAY_OPTION: HyprOption = HyprOption {
    name: "input:repeat_delay",
    kind: "int",
};
const SENSITIVITY_OPTION: HyprOption = HyprOption {
    name: "input:sensitivity",
    kind: "float",
};
const NATURAL_SCROLL_OPTION: HyprOption = HyprOption {
    name: "input:natural_scroll",
    kind: "bool",
};
const TOUCHPAD_NATURAL_SCROLL_OPTION: HyprOption = HyprOption {
    name: "input:touchpad:natural_scroll",
    kind: "bool",
};
const TAP_TO_CLICK_OPTION: HyprOption = HyprOption {
    name: "input:touchpad:tap-to-click",
    kind: "bool",
};
const SCROLL_FACTOR_OPTION: HyprOption = HyprOption {
    name: "input:touchpad:scroll_factor",
    kind: "float",
};

impl HyprOption {
    fn ask(self) -> String {
        format!("getoption {}", self.name)
    }

    fn value(self, answer: Option<&Value>) -> Value {
        answer
            .and_then(|answer| answer.get(self.kind).cloned())
            .unwrap_or(Value::Null)
    }

    fn hundredths(self, answer: Option<&Value>) -> Value {
        self.value(answer)
            .as_f64()
            .map_or(Value::Null, |number| json!(in_hundredths(number)))
    }
}

#[derive(Default)]
pub(super) struct InEffect {
    pub(super) keyboard: Option<Keyboard>,
    pub(super) repeat_rate: Value,
    pub(super) repeat_delay: Value,
    pub(super) sensitivity: Value,
    pub(super) natural_scroll_mouse: Value,
    pub(super) natural_scroll_touchpad: Value,
    pub(super) tap_to_click: Value,
    pub(super) scroll_speed: Value,
    pub(super) has_touchpad: Option<bool>,
}

impl InEffect {
    pub(super) async fn read() -> io::Result<Self> {
        let [
            layout,
            variant,
            options,
            repeat_rate,
            repeat_delay,
            sensitivity,
            natural_scroll_mouse,
            natural_scroll_touchpad,
            tap_to_click,
            scroll_speed,
            devices,
        ] = answers([
            KB_LAYOUT_OPTION.ask(),
            KB_VARIANT_OPTION.ask(),
            KB_OPTIONS_OPTION.ask(),
            REPEAT_RATE_OPTION.ask(),
            REPEAT_DELAY_OPTION.ask(),
            SENSITIVITY_OPTION.ask(),
            NATURAL_SCROLL_OPTION.ask(),
            TOUCHPAD_NATURAL_SCROLL_OPTION.ask(),
            TAP_TO_CLICK_OPTION.ask(),
            SCROLL_FACTOR_OPTION.ask(),
            DEVICES_QUERY.to_string(),
        ])
        .await?;
        Ok(Self {
            keyboard: keyboard_of(layout.as_ref(), variant.as_ref(), options.as_ref()),
            repeat_rate: REPEAT_RATE_OPTION.value(repeat_rate.as_ref()),
            repeat_delay: REPEAT_DELAY_OPTION.value(repeat_delay.as_ref()),
            sensitivity: SENSITIVITY_OPTION.hundredths(sensitivity.as_ref()),
            natural_scroll_mouse: NATURAL_SCROLL_OPTION.value(natural_scroll_mouse.as_ref()),
            natural_scroll_touchpad: TOUCHPAD_NATURAL_SCROLL_OPTION
                .value(natural_scroll_touchpad.as_ref()),
            tap_to_click: TAP_TO_CLICK_OPTION.value(tap_to_click.as_ref()),
            scroll_speed: SCROLL_FACTOR_OPTION.hundredths(scroll_speed.as_ref()),
            has_touchpad: devices.as_ref().and_then(lists_touchpad),
        })
    }
}

async fn answers<const COUNT: usize>(asks: [String; COUNT]) -> io::Result<[Option<Value>; COUNT]> {
    socket::query_each(&asks)
        .await?
        .try_into()
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
}

async fn feel_default(code: &str) -> Value {
    socket::lua_returned(code)
        .await
        .ok()
        .and_then(|answer| answer.parse::<f64>().ok())
        .map_or(Value::Null, |number| json!(in_hundredths(number)))
}

pub(super) async fn sensitivity_default() -> Value {
    feel_default(SENSITIVITY_DEFAULT).await
}

pub(super) async fn scroll_speed_default() -> Value {
    feel_default(SCROLL_SPEED_DEFAULT).await
}

pub(super) async fn copilot_key_in_effect() -> Value {
    let Ok(said) = socket::lua_returned(COPILOT_KEY_IN_USE).await else {
        return Value::Null;
    };
    CopilotKeyUse::of(&said).map_or(Value::Null, |in_use| json!(in_use))
}

pub(super) async fn keyboard_in_effect() -> Option<Keyboard> {
    let [layout, variant, options] = answers([
        KB_LAYOUT_OPTION.ask(),
        KB_VARIANT_OPTION.ask(),
        KB_OPTIONS_OPTION.ask(),
    ])
    .await
    .ok()?;
    keyboard_of(layout.as_ref(), variant.as_ref(), options.as_ref())
}

fn keyboard_of(
    layout: Option<&Value>,
    variant: Option<&Value>,
    options: Option<&Value>,
) -> Option<Keyboard> {
    Some(Keyboard::of(
        KB_LAYOUT_OPTION.value(layout).as_str()?,
        KB_VARIANT_OPTION.value(variant).as_str()?,
        KB_OPTIONS_OPTION.value(options).as_str()?,
    ))
}

fn lists_touchpad(devices: &Value) -> Option<bool> {
    let mice = devices["mice"].as_array()?;
    Some(mice.iter().any(|mouse| {
        mouse["name"]
            .as_str()
            .is_some_and(|name| name.contains(TOUCHPAD_WORD))
    }))
}

pub(super) async fn run_again(parts: &[Part]) -> Result<(), CmdError> {
    let mut first_failure = None;
    for part in parts {
        if let Err(error) = socket::config_file_runs_again(part.file()).await {
            first_failure.get_or_insert_with(|| {
                CmdError::new("failed", format!("{}: {error}", part.file()))
            });
        }
    }
    first_failure.map_or(Ok(()), Err)
}
