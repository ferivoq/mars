use std::collections::HashMap;
use std::time::Duration;

use tokio::time;
use zbus::Connection;
use zbus::fdo::ObjectManagerProxy;
use zbus::zvariant::OwnedValue;

pub(super) const TELEPHONY: &str = "org.pipewire.Telephony";
pub(super) const TELEPHONY_PATH: &str = "/org/pipewire/Telephony";
pub(super) const GATEWAY: &str = "org.pipewire.Telephony.AudioGateway1";
pub(super) const TRANSPORT: &str = "org.pipewire.Telephony.AudioGatewayTransport1";
pub(super) const CALL: &str = "org.pipewire.Telephony.Call1";
const LIST_LIMIT: Duration = Duration::from_secs(3);
const INCOMING: &str = "incoming";
const WAITING: &str = "waiting";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) path: String,
    pub(super) address: Option<String>,
    pub(super) call: Option<Line>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) state: String,
    pub(super) number: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) gateway: String,
    pub(crate) call: String,
    pub(crate) waiting: bool,
}

pub(super) async fn listed(bus: &Connection) -> zbus::Result<Vec<Part>> {
    time::timeout(LIST_LIMIT, listed_all(bus))
        .await
        .map_err(|_| zbus::Error::Failure("listing the hands-free calls took too long".into()))?
}

async fn listed_all(bus: &Connection) -> zbus::Result<Vec<Part>> {
    let mut parts = parts_of(managed(bus, TELEPHONY_PATH).await?);
    let gateways: Vec<String> = parts
        .iter()
        .filter(|part| part.address.is_some())
        .map(|part| part.path.clone())
        .collect();
    for gateway in gateways {
        let objects = managed(bus, &gateway).await?;
        parts.extend(
            parts_of(objects)
                .into_iter()
                .filter(|part| part.call.is_some()),
        );
    }
    Ok(parts)
}

type Managed = HashMap<
    zbus::zvariant::OwnedObjectPath,
    HashMap<zbus::names::OwnedInterfaceName, HashMap<String, OwnedValue>>,
>;

async fn managed(bus: &Connection, path: &str) -> zbus::Result<Managed> {
    ObjectManagerProxy::builder(bus)
        .destination(TELEPHONY)?
        .path(path.to_owned())?
        .build()
        .await?
        .get_managed_objects()
        .await
        .map_err(zbus::Error::from)
}

fn parts_of(objects: Managed) -> Vec<Part> {
    objects
        .into_iter()
        .map(|(path, interfaces)| {
            let interfaces: HashMap<String, HashMap<String, OwnedValue>> = interfaces
                .into_iter()
                .map(|(name, properties)| (name.to_string(), properties))
                .collect();
            Part {
                path: path.to_string(),
                address: interfaces
                    .get(GATEWAY)
                    .and_then(|properties| text(properties, "Address")),
                call: interfaces.get(CALL).map(|properties| Line {
                    state: text(properties, "State").unwrap_or_default(),
                    number: text(properties, "LineIdentification").unwrap_or_default(),
                }),
            }
        })
        .collect()
}

fn text(properties: &HashMap<String, OwnedValue>, name: &str) -> Option<String> {
    properties
        .get(name)
        .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
}

pub(super) fn has_gateway(parts: &[Part], address: &str) -> bool {
    parts.iter().any(|part| {
        part.address
            .as_deref()
            .is_some_and(|its| its.eq_ignore_ascii_case(address))
    })
}

pub(super) fn any_call(parts: &[Part], address: &str) -> bool {
    parts
        .iter()
        .filter(|gateway| {
            gateway
                .address
                .as_deref()
                .is_some_and(|its| its.eq_ignore_ascii_case(address))
        })
        .any(|gateway| {
            parts.iter().any(|part| {
                part.call.is_some()
                    && part
                        .path
                        .strip_prefix(gateway.path.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
            })
        })
}

pub(super) fn matching(parts: &[Part], address: &str, number: &str) -> Option<Found> {
    let mut ringing: Vec<(Found, &Line)> = parts
        .iter()
        .filter(|gateway| {
            gateway
                .address
                .as_deref()
                .is_some_and(|its| its.eq_ignore_ascii_case(address))
        })
        .flat_map(|gateway| {
            parts.iter().filter_map(move |part| {
                let line = part
                    .call
                    .as_ref()
                    .filter(|line| line.state == INCOMING || line.state == WAITING)?;
                part.path
                    .strip_prefix(gateway.path.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
                    .then(|| {
                        let found = Found {
                            gateway: gateway.path.clone(),
                            call: part.path.clone(),
                            waiting: line.state == WAITING,
                        };
                        (found, line)
                    })
            })
        })
        .collect();
    ringing.sort_by(|left, right| left.0.call.cmp(&right.0.call));
    if number.trim().is_empty() {
        return match ringing.len() {
            1 => ringing.pop().map(|(found, _)| found),
            _ => None,
        };
    }
    ringing
        .into_iter()
        .find(|(_, line)| same_number(&line.number, number))
        .map(|(found, _)| found)
}

fn same_number(left: &str, right: &str) -> bool {
    let digits = |text: &str| {
        text.chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
    };
    let (left, right) = (digits(left), digits(right));
    !left.is_empty() && !right.is_empty() && (left.ends_with(&right) || right.ends_with(&left))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDRESS: &str = "40:DE:00:00:00:01";

    fn gateway(path: &str, address: &str) -> Part {
        Part {
            path: path.to_owned(),
            address: Some(address.to_owned()),
            call: None,
        }
    }

    fn call(path: &str, state: &str, number: &str) -> Part {
        Part {
            path: path.to_owned(),
            address: None,
            call: Some(Line {
                state: state.to_owned(),
                number: number.to_owned(),
            }),
        }
    }

    fn rig() -> Vec<Part> {
        vec![
            gateway("/t/ag1", "40:de:00:00:00:02"),
            call("/t/ag1/call1", "incoming", "+15550100"),
            gateway("/t/ag2", ADDRESS),
            call("/t/ag2/call1", "incoming", "+15550101"),
        ]
    }

    #[test]
    fn a_call_is_matched_through_its_phones_gateway_by_address() {
        let found = matching(&rig(), ADDRESS, "+15550101").expect("a call");
        assert_eq!(found.gateway, "/t/ag2");
        assert_eq!(found.call, "/t/ag2/call1");
        assert!(matching(&rig(), ADDRESS, "").is_some());
    }

    #[test]
    fn a_gateway_for_an_address_is_found_with_or_without_a_call() {
        assert!(has_gateway(&rig(), ADDRESS));
        assert!(has_gateway(
            &[gateway("/t/ag2", ADDRESS)],
            "40:de:00:00:00:01"
        ));
        assert!(!has_gateway(&rig(), "40:DE:00:00:00:09"));
        assert!(!has_gateway(&[], ADDRESS));
    }

    #[test]
    fn a_waiting_call_matches_and_is_marked_waiting() {
        let parts = vec![
            gateway("/t/ag1", ADDRESS),
            call("/t/ag1/call1", "waiting", "+1 555 0100"),
        ];
        let found = matching(&parts, ADDRESS, "5550100").expect("a call");
        assert!(found.waiting);
        assert!(
            !matching(&rig(), ADDRESS, "+15550101")
                .expect("a call")
                .waiting
        );
    }

    #[test]
    fn a_phone_has_a_call_while_any_call_hangs_under_its_gateway() {
        let parts = vec![
            gateway("/t/ag1", ADDRESS),
            call("/t/ag1/call1", "active", ""),
        ];
        assert!(any_call(&parts, ADDRESS));
        assert!(!any_call(&parts[..1], ADDRESS));
        assert!(!any_call(&parts, "40:DE:00:00:00:09"));
    }

    #[test]
    fn only_a_ringing_call_matches() {
        let parts = vec![
            gateway("/t/ag2", ADDRESS),
            call("/t/ag2/call1", "active", ""),
            call("/t/ag2/call2", "held", ""),
        ];
        assert_eq!(matching(&parts, ADDRESS, ""), None);
        assert_eq!(matching(&rig(), "40:DE:00:00:00:09", ""), None);
        assert_eq!(matching(&[gateway("/t/ag2", ADDRESS)], ADDRESS, ""), None);
    }

    #[test]
    fn a_gateway_is_not_a_prefix_of_another_gateways_calls() {
        let parts = vec![
            gateway("/t/ag1", ADDRESS),
            call("/t/ag10/call1", "incoming", ""),
        ];
        assert_eq!(matching(&parts, ADDRESS, ""), None);
    }

    #[test]
    fn a_call_with_a_number_matches_only_that_number() {
        let parts = vec![
            gateway("/t/ag1", ADDRESS),
            call("/t/ag1/call1", "incoming", "+1 555 0100"),
            call("/t/ag1/call2", "incoming", "+1 555 0199"),
        ];
        assert_eq!(
            matching(&parts, ADDRESS, "5550199").expect("a call").call,
            "/t/ag1/call2"
        );
        assert_eq!(matching(&parts, ADDRESS, "5550123"), None);
        assert_eq!(matching(&rig(), ADDRESS, "5550100"), None);
    }

    #[test]
    fn a_call_without_a_number_matches_only_when_it_is_the_one_ringing() {
        let parts = vec![
            gateway("/t/ag1", ADDRESS),
            call("/t/ag1/call1", "incoming", "+1 555 0100"),
            call("/t/ag1/call2", "incoming", "+1 555 0199"),
        ];
        assert_eq!(matching(&parts, ADDRESS, ""), None);
        assert_eq!(
            matching(&parts[..2], ADDRESS, "").expect("a call").call,
            "/t/ag1/call1"
        );
    }
}
