use mars_core_kit::{hooks, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use mars_core_bar::modules::bar;

    pub mod ext;
}
