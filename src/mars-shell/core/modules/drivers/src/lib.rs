#[cfg(test)]
use mars_core_kit::options;
use mars_core_kit::{args, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use mars_core_about::modules::about;
    use mars_core_activity::modules::activity;

    pub mod drivers;
}
