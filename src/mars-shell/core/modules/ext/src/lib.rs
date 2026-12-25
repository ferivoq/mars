#[cfg(test)]
use mars_core_kit::options;
use mars_core_kit::{hooks, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use mars_core_bar::modules::bar;
    use mars_core_theme_settings::modules::theme;

    pub mod ext;
}
