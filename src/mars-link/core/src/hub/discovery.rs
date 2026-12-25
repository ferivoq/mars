use std::collections::HashMap;
use std::collections::HashSet;
use std::net::IpAddr;
use std::net::SocketAddr;
use std::time::Duration;
use std::time::Instant;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use mars_link_proto::Beacon;
use mars_link_proto::BeaconKey;
use mars_link_proto::BeaconKind;
use mars_link_proto::PeerBeaconKey;
use mars_link_proto::PublicKey;
use mars_link_proto::beacon_port;

use super::Hub;
use crate::beacon_sockets::BeaconSockets;
use crate::beacon_sockets::Heard;
use crate::beacon_sockets::Sweeping;
use crate::networks::Interfaces;
use crate::networks::LocalNetwork;
use crate::store::Pair;

const FIRST_INTERVAL: Duration = Duration::from_secs(2);
const LONGEST_BETWEEN_SWEEPS: Duration = Duration::from_mins(5);
const LONGEST_WHILE_PAIRING: Duration = Duration::from_secs(8);
const DAY: Duration = Duration::from_hours(24);
const AFTER_MIDNIGHT: Duration = Duration::from_secs(1);
const NEARBY_LOOK_GAP: Duration = Duration::from_mins(2);

struct Pace {
    next: Option<Instant>,
    interval: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            next: None,
            interval: FIRST_INTERVAL,
        }
    }
}

impl Pace {
    fn restart(&mut self) {
        self.interval = FIRST_INTERVAL;
        self.once_now();
    }

    fn once_now(&mut self) {
        self.next = Some(Instant::now());
    }

    fn is_due(&self, now: Instant) -> bool {
        self.next.is_some_and(|at| at <= now)
    }

    fn slow_down(&mut self, now: Instant, longest: Duration) {
        self.interval = self.interval.min(longest);
        self.next = Some(now + self.interval);
        self.interval = (self.interval * 2).min(longest);
    }
}

pub(super) struct Announcing {
    rounds: Pace,
    sweeps: Pace,
    longest_between_rounds: Duration,
}

impl Announcing {
    pub(super) fn new(longest_between_rounds: Duration) -> Self {
        Self {
            rounds: Pace::default(),
            sweeps: Pace::default(),
            longest_between_rounds,
        }
    }

    pub(super) fn next_at(&self) -> Option<Instant> {
        [self.rounds.next, self.sweeps.next]
            .into_iter()
            .flatten()
            .min()
    }

    pub(super) fn restart(&mut self) {
        self.rounds.restart();
        self.sweeps.restart();
    }

    fn once_now(&mut self) {
        self.rounds.once_now();
        self.sweeps.once_now();
    }

    fn sweep_is_due(&self, now: Instant) -> bool {
        self.sweeps.is_due(now)
    }

    fn after_round(&mut self, now: Instant, anyone_missing: bool, pairing: bool) {
        if !anyone_missing {
            self.rounds.next = None;
            self.sweeps.next = None;
            return;
        }
        let (longest_round, longest_sweep) = if pairing {
            (LONGEST_WHILE_PAIRING, LONGEST_WHILE_PAIRING)
        } else {
            (self.longest_between_rounds, LONGEST_BETWEEN_SWEEPS)
        };
        if self.sweeps.is_due(now) {
            self.sweeps.slow_down(now, longest_sweep);
        }
        self.rounds.slow_down(now, longest_round);
    }
}

#[derive(Default)]
pub(super) struct NearbyLooks {
    last: HashMap<PublicKey, Instant>,
}

impl NearbyLooks {
    fn due(&mut self, peer: PublicKey, now: Instant) -> bool {
        let waiting = self
            .last
            .get(&peer)
            .is_some_and(|&last| now.duration_since(last) < NEARBY_LOOK_GAP);
        if !waiting {
            self.last.insert(peer, now);
        }
        !waiting
    }

    pub(super) fn forget(&mut self, peer: PublicKey) {
        self.last.remove(&peer);
    }
}

impl Hub {
    pub(super) fn on_nearby(&mut self, peer: PublicKey) {
        if self.pair(peer).is_none() || self.has_network_link(peer) {
            return;
        }
        if !self.nearby.due(peer, Instant::now()) {
            return;
        }
        log::info!("{peer} is nearby without a network link: announcing now");
        self.refresh_networks();
        self.announcing.once_now();
    }

    pub(super) fn refresh_networks(&mut self) {
        #[cfg(not(test))]
        let Interfaces { networks, running } = Interfaces::read();
        #[cfg(test)]
        let Interfaces { networks, running } =
            self.rig.interfaces.clone().unwrap_or_else(Interfaces::read);
        let came_back = running.difference(&self.running).next().is_some();
        self.running = running;
        if came_back {
            self.announcing.restart();
        }
        if networks == self.networks {
            return;
        }
        let joined_one = networks
            .iter()
            .any(|network| !self.networks.contains(network));
        let gone: Vec<LocalNetwork> = self
            .networks
            .iter()
            .filter(|network| !networks.contains(network))
            .copied()
            .collect();
        log::info!("local networks now {networks:?}");
        self.networks = networks;
        self.end_links_through(&gone);
        self.tell_networks_to_everyone();
        if joined_one {
            self.announcing.restart();
        }
    }

    pub(super) fn refresh_beacon_ports(&mut self) {
        #[cfg(test)]
        if self.rig.deaf {
            return;
        }
        let now = SystemTime::now();
        let days = [now - DAY, now, now + DAY];
        let ports: HashSet<u16> = self
            .pairs
            .iter()
            .flat_map(|pair| days.map(|day| beacon_port(&pair.secret, day)))
            .chain(self.joining_beacon_port())
            .collect();
        self.beacon_sockets.listen_on(&ports);
    }

    pub(super) fn announce(&mut self) {
        let round_at = Instant::now();
        let now = SystemTime::now();
        let me = self.identity.public();
        let broadcasts: Vec<IpAddr> = self
            .networks
            .iter()
            .map(|network| IpAddr::V4(network.broadcast))
            .collect();
        let mut sweeping = Vec::new();
        for pair in self
            .pairs
            .iter()
            .filter(|pair| !self.has_network_link(pair.key))
        {
            let key = BeaconKey::for_sender(&pair.secret, &me);
            let port = beacon_port(&pair.secret, now);
            let beacon = self.beacon(now, BeaconKind::Announce);
            for target in broadcasts.iter().copied().chain(pair.last_address) {
                self.beacon_sockets
                    .send_if_possible(&key.seal(beacon), SocketAddr::new(target, port));
            }
            sweeping.push((Sweeping::Sealed(key.seal(beacon)), port));
        }
        let pairing_beacon = self.pairing_beacon(now);
        let pairing = pairing_beacon.is_some();
        sweeping.extend(pairing_beacon);
        let anyone_missing = !sweeping.is_empty();
        if anyone_missing && self.announcing.sweep_is_due(round_at) {
            self.sweep(sweeping);
        }
        self.announcing
            .after_round(round_at, anyone_missing, pairing);
    }

    fn sweep(&mut self, datagrams: Vec<(Sweeping, u16)>) {
        let subnets = self.subnets_to_reach();
        if subnets.is_empty() {
            if self.pairing.is_some() {
                log::debug!("pairing: no other network remembered here to reach a device on");
            }
            return;
        }
        log::info!(
            "reaching for {} device(s) across {subnets:?}",
            datagrams.len()
        );
        let hosts = subnets.iter().flat_map(|subnet| subnet.hosts()).collect();
        self.beacon_sockets.sweep(datagrams, hosts);
    }

    pub(super) fn on_datagram(&mut self, bytes: &[u8], from: SocketAddr, heard: Heard) {
        if heard == Heard::OnSender && self.heard_pairing_answer(bytes, from) {
            return;
        }
        if self.heard_pairing_beacon(bytes, from, heard) {
            return;
        }
        let now = SystemTime::now();
        let keys: Vec<PeerBeaconKey> = self.pairs.iter().map(receiving_key).collect();
        let Some(received) = self.inbox.accept(bytes, &keys, now) else {
            return;
        };
        let peer = received.from;
        let sight = Sight {
            heard,
            kind: received.beacon.kind,
            elsewhere: self.is_elsewhere(from.ip()),
            smaller_key: self.identity.public() < peer,
        };
        match sight.reaction() {
            Reaction::Dial => {
                if heard == Heard::OnSender {
                    log::info!("{peer} answered from {from}: dialing it");
                }
                self.dial(peer, SocketAddr::new(from.ip(), received.beacon.link_port));
            }
            Reaction::AnswerBack => {
                log::info!("{peer} reached in from {from}: answering back");
                self.answer_beacon(peer, now, |sockets, datagram, _| {
                    sockets.reply(heard, datagram, from);
                });
            }
            Reaction::AnswerAtBeaconPort => {
                self.answer_beacon(peer, now, |sockets, datagram, port| {
                    sockets.send_if_possible(datagram, SocketAddr::new(from.ip(), port));
                });
            }
            Reaction::Nothing => {}
        }
    }

    fn answer_beacon(
        &self,
        peer: PublicKey,
        now: SystemTime,
        send: impl FnOnce(&BeaconSockets, &[u8], u16),
    ) {
        let Some(pair) = self.pair(peer) else {
            return;
        };
        let key = BeaconKey::for_sender(&pair.secret, &self.identity.public());
        let datagram = key.seal(self.beacon(now, BeaconKind::Answer));
        send(
            &self.beacon_sockets,
            &datagram,
            beacon_port(&pair.secret, now),
        );
    }

    fn beacon(&self, now: SystemTime, kind: BeaconKind) -> Beacon {
        Beacon {
            sent_at: now,
            link_port: self.link_port,
            kind,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reaction {
    Dial,
    AnswerBack,
    AnswerAtBeaconPort,
    Nothing,
}

#[derive(Clone, Copy)]
struct Sight {
    heard: Heard,
    kind: BeaconKind,
    elsewhere: bool,
    smaller_key: bool,
}

impl Sight {
    fn reaction(self) -> Reaction {
        if self.heard == Heard::OnSender {
            return Reaction::Dial;
        }
        if self.elsewhere && self.kind == BeaconKind::Announce {
            return Reaction::AnswerBack;
        }
        if self.smaller_key {
            return Reaction::Dial;
        }
        if self.kind == BeaconKind::Announce {
            return Reaction::AnswerAtBeaconPort;
        }
        Reaction::Nothing
    }
}

fn receiving_key(pair: &Pair) -> PeerBeaconKey {
    PeerBeaconKey {
        peer: pair.key,
        key: BeaconKey::for_sender(&pair.secret, &pair.key),
    }
}

pub(super) fn next_utc_midnight(now: Instant) -> Instant {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let into_day = Duration::from_secs(since_epoch.as_secs() % DAY.as_secs());
    now + DAY.saturating_sub(into_day) + AFTER_MIDNIGHT
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::net::Ipv4Addr;
    use std::path::PathBuf;

    use super::*;
    use crate::carrier::Route;
    use crate::hub::Rig;
    use crate::node::Node;
    use crate::node::NodeConfig;

    const LISTENER: Heard = Heard::OnListener(41_000);
    const LONGEST_BETWEEN_ROUNDS: Duration = Duration::from_secs(30);
    const HOME: LocalNetwork = LocalNetwork {
        address: Ipv4Addr::new(192, 168, 1, 2),
        netmask: Ipv4Addr::new(255, 255, 255, 0),
        broadcast: Ipv4Addr::new(192, 168, 1, 255),
    };

    fn slowed_down(rounds: usize) -> Announcing {
        let mut announcing = Announcing::new(LONGEST_BETWEEN_ROUNDS);
        announcing.restart();
        slow_down(&mut announcing, rounds);
        announcing
    }

    fn slow_down(announcing: &mut Announcing, rounds: usize) {
        for _ in 0..rounds {
            let at = announcing.next_at().unwrap().max(Instant::now());
            announcing.after_round(at, true, false);
        }
    }

    struct SlowHub {
        hub: Hub,
        state: PathBuf,
    }

    impl SlowHub {
        fn new(name: &str) -> Self {
            let state =
                std::env::temp_dir().join(format!("mars-link-hub-{name}-{}", std::process::id()));
            std::fs::remove_dir_all(&state).ok();
            let (mut node, _, _) = Node::start(NodeConfig {
                state_dir: state.clone(),
                name: name.to_owned(),
                direct_group: None,
                longest_between_rounds: LONGEST_BETWEEN_ROUNDS,
            })
            .unwrap();
            node.rig(Rig {
                interfaces: Some(Interfaces {
                    networks: vec![HOME],
                    running: BTreeSet::from([HOME.address]),
                }),
                place: Some("home".to_owned()),
                deaf: true,
            });
            let mut hub = node.into_hub();
            hub.refresh_networks();
            slow_down(&mut hub.announcing, 10);
            Self { hub, state }
        }

        fn running(&mut self, running: BTreeSet<Ipv4Addr>) {
            self.hub.rig.interfaces.as_mut().unwrap().running = running;
            self.hub.refresh_networks();
        }

        fn looks_afresh(&self) -> bool {
            self.hub.announcing.rounds.interval == FIRST_INTERVAL
                && self.hub.announcing.sweep_is_due(Instant::now())
        }
    }

    impl Drop for SlowHub {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.state).ok();
        }
    }

    #[tokio::test]
    async fn an_interface_running_again_with_the_address_it_had_restarts_the_search() {
        let mut slow = SlowHub::new("running-again");
        slow.running(BTreeSet::from([HOME.address]));
        assert!(!slow.looks_afresh());
        slow.running(BTreeSet::new());
        assert!(!slow.looks_afresh());
        slow.running(BTreeSet::from([HOME.address]));
        assert!(slow.looks_afresh());
    }

    #[tokio::test]
    async fn an_address_inside_the_direct_group_is_not_where_a_device_is_looked_for() {
        let mut slow = SlowHub::new("group-address");
        let peer = SocketAddr::from(([10, 42, 0, 24], 41_000));
        let route = Route::Network {
            peer,
            local: IpAddr::V4(Ipv4Addr::LOCALHOST),
        };
        assert_eq!(slow.hub.address_to_remember(route), Some(peer.ip()));
        slow.hub.set_direct_group_interface(Some("lo".to_owned()));
        assert_eq!(slow.hub.address_to_remember(route), None);
    }

    #[tokio::test]
    async fn a_device_back_on_a_network_already_known_restarts_the_search() {
        let mut slow = SlowHub::new("back-on-a-network");
        let peer = mars_link_proto::Identity::generate().public();
        let home = serde_json::from_str(r#"{"subnets": ["192.168.2.0/24"]}"#).unwrap();
        let nowhere = serde_json::from_str(r#"{"subnets": []}"#).unwrap();
        slow.hub.learn_networks(peer, &home);
        slow_down(&mut slow.hub.announcing, 10);
        slow.hub.learn_networks(peer, &home);
        assert!(!slow.looks_afresh(), "nothing changed");
        slow.hub.learn_networks(peer, &nowhere);
        assert!(!slow.looks_afresh(), "it left its network");
        slow.hub.learn_networks(peer, &home);
        assert!(slow.looks_afresh(), "it joined it again");
    }

    #[test]
    fn a_round_asked_for_now_keeps_the_pace_it_had() {
        let mut announcing = slowed_down(2);
        let pace = announcing.rounds.interval;
        assert_eq!(pace, FIRST_INTERVAL * 4);
        announcing.once_now();
        assert!(announcing.next_at().unwrap() <= Instant::now());
        assert!(announcing.sweep_is_due(Instant::now()));
        assert_eq!(announcing.rounds.interval, pace);
        assert_eq!(announcing.sweeps.interval, pace);
    }

    #[test]
    fn rounds_go_on_every_half_minute_while_sweeps_slow_to_five() {
        let announcing = slowed_down(60);
        assert_eq!(announcing.rounds.interval, LONGEST_BETWEEN_ROUNDS);
        assert_eq!(announcing.sweeps.interval, LONGEST_BETWEEN_SWEEPS);
        let next = announcing.next_at().unwrap();
        assert_eq!(Some(next), announcing.rounds.next);
        assert!(!announcing.sweep_is_due(next));
    }

    #[test]
    fn nothing_is_sent_once_nobody_is_missing() {
        let mut announcing = slowed_down(3);
        announcing.after_round(Instant::now(), false, false);
        assert_eq!(announcing.next_at(), None);
    }

    #[test]
    fn a_device_in_reach_is_looked_for_once_per_gap() {
        let peer = mars_link_proto::Identity::generate().public();
        let other = mars_link_proto::Identity::generate().public();
        let mut looks = NearbyLooks::default();
        let start = Instant::now();
        assert!(looks.due(peer, start));
        assert!(!looks.due(peer, start + NEARBY_LOOK_GAP / 2));
        assert!(looks.due(other, start + NEARBY_LOOK_GAP / 2));
        assert!(looks.due(peer, start + NEARBY_LOOK_GAP));
    }

    fn sight(heard: Heard, kind: BeaconKind, elsewhere: bool, smaller_key: bool) -> Reaction {
        Sight {
            heard,
            kind,
            elsewhere,
            smaller_key,
        }
        .reaction()
    }

    #[test]
    fn on_one_network_the_smaller_key_dials_and_the_other_answers_at_the_beacon_port() {
        use BeaconKind::{Announce, Answer};
        assert_eq!(sight(LISTENER, Announce, false, true), Reaction::Dial);
        assert_eq!(sight(LISTENER, Answer, false, true), Reaction::Dial);
        assert_eq!(
            sight(LISTENER, Announce, false, false),
            Reaction::AnswerAtBeaconPort
        );
        assert_eq!(sight(LISTENER, Answer, false, false), Reaction::Nothing);
    }

    #[test]
    fn a_beacon_from_elsewhere_is_answered_back_whatever_the_keys() {
        use BeaconKind::{Announce, Answer};
        assert_eq!(sight(LISTENER, Announce, true, true), Reaction::AnswerBack);
        assert_eq!(sight(LISTENER, Announce, true, false), Reaction::AnswerBack);
        assert_eq!(sight(LISTENER, Answer, true, true), Reaction::Dial);
        assert_eq!(sight(LISTENER, Answer, true, false), Reaction::Nothing);
    }

    #[test]
    fn whoever_hears_an_answer_to_its_own_beacon_dials() {
        for kind in [BeaconKind::Announce, BeaconKind::Answer] {
            for elsewhere in [false, true] {
                for smaller_key in [false, true] {
                    assert_eq!(
                        sight(Heard::OnSender, kind, elsewhere, smaller_key),
                        Reaction::Dial
                    );
                }
            }
        }
    }
}
