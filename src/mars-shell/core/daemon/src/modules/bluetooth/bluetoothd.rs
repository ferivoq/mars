use zbus::Connection;
use zbus::message::Header;
use zbus::names::BusName;

use super::view::BLUEZ;

pub(super) async fn sent_by_bluetoothd(conn: &Connection, header: &Header<'_>) -> bool {
    let Ok(dbus) = zbus::fdo::DBusProxy::new(conn).await else {
        return false;
    };
    let Ok(name) = BusName::try_from(BLUEZ) else {
        return false;
    };
    let owner = dbus.get_name_owner(name).await.ok();
    let sender = header.sender().map(ToString::to_string);
    owner.is_some_and(|owner| Some(owner.to_string()) == sender)
}
