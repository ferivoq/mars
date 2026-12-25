use jiff::Timestamp;
use zbus::Connection;
use zbus::proxy::MethodFlags;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Structure;

use crate::util::objmgr;
use crate::util::objmgr::PROPERTIES;

pub(super) const SERVICE: &str = "org.freedesktop.timesync1";
pub(super) const PATH: &str = "/org/freedesktop/timesync1";
const MANAGER: &str = "org.freedesktop.timesync1.Manager";
const LAST_REPLY: &str = "NTPMessage";
const REPLY_ARRIVED: usize = 11;

pub(super) async fn last_check(connection: &Connection) -> Option<Timestamp> {
    let properties = objmgr::plain(connection, SERVICE, PATH, PROPERTIES)
        .await
        .ok()?;
    let reply: OwnedValue = properties
        .call_with_flags(
            "Get",
            MethodFlags::NoAutoStart.into(),
            &(MANAGER, LAST_REPLY),
        )
        .await
        .ok()??;
    arrived(&Structure::try_from(reply).ok()?)
}

fn arrived(reply: &Structure<'_>) -> Option<Timestamp> {
    let microseconds: u64 = reply.fields().get(REPLY_ARRIVED)?.downcast_ref().ok()?;
    let microseconds = i64::try_from(microseconds).ok().filter(|time| *time > 0)?;
    Timestamp::from_microsecond(microseconds).ok()
}

#[cfg(test)]
mod tests {
    use zbus::zvariant::StructureBuilder;

    use super::*;

    fn reply(arrived: u64) -> Structure<'static> {
        StructureBuilder::new()
            .add_field(0_u32)
            .add_field(4_u32)
            .add_field(4_u32)
            .add_field(2_u32)
            .add_field(-25_i32)
            .add_field(5966_u64)
            .add_field(1174_u64)
            .add_field(vec![194_u8, 58, 200, 20])
            .add_field(1_u64)
            .add_field(2_u64)
            .add_field(3_u64)
            .add_field(arrived)
            .add_field(false)
            .add_field(9_u64)
            .add_field(7_u64)
            .build()
            .unwrap()
    }

    #[test]
    fn the_last_check_is_when_the_servers_reply_arrived() {
        assert_eq!(
            arrived(&reply(1_798_165_721_442_805)).unwrap().as_second(),
            1_798_165_721
        );
        assert_eq!(arrived(&reply(0)), None);
    }
}
