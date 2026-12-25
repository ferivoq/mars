use mars_core_kit::{args, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use mars_core_display::modules::display;
    use mars_core_hypr_socket::modules::hypr;

    pub mod osd;
}
