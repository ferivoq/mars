"""What is reachable on trusted networks and on public ones: the choices, whom each change asks,
and the nftables table they make for the networks joined now."""

import json
import socket
import unittest
from unittest import mock

import support
from test_firewall import OWN, PROFILE, FirewallCase, firewall, tuple_line

networks, reach = firewall.networks, firewall.reach
HOME, CAFE = "wifi:psk:" + b"Home".hex(), "wifi:open:" + b"Cafe".hex()
ROUTER = "aa:bb:cc:dd:ee:01"
CABLE = f"wired:{ROUTER}"
PROFILES = PROFILE + """
[LocalSend]
title=LocalSend
description=Nearby devices send files to this computer
ports=53317/tcp|53317/udp

[SSH]
title=SSH server
description=SSH server
ports=22/tcp
"""
PORT = "Mars: allowed port"


def link(name, kind, **more):
    return {"Name": name, "Type": kind, "CarrierState": "carrier", "AdministrativeState": "configured",
            **more}


def station(name="wlan0", ssid="Home"):
    return link(name, "wlan", WirelessLanInterfaceTypeString="station", SSID=ssid)


def cable(name="enp1s0", gateway="192.168.1.1"):
    routes = [{"Family": socket.AF_INET, "DestinationPrefixLength": 0,
               "Gateway": list(socket.inet_aton(gateway))}] if gateway else []
    return link(name, "ether", Routes=routes)


def value(data):
    return {"type": "s", "data": data}


def iwd(joined=None, saved=(), device="wlan0"):
    """iwd's tree as busctl prints it."""
    tree = {f"/known/{i}": {"net.connman.iwd.KnownNetwork": {"Name": value(name), "Type": value(kind)}}
            for i, (name, kind) in enumerate(saved)}
    station_now = {"State": value("connected")}
    if joined:
        tree["/net/1"] = {"net.connman.iwd.Network": {"Name": value(joined[0]), "Type": value(joined[1])}}
        station_now["ConnectedNetwork"] = value("/net/1")
    tree["/dev"] = {"net.connman.iwd.Device": {"Name": value(device)}, "net.connman.iwd.Station": station_now}
    return json.dumps({"type": "a{oa{sa{sv}}}", "data": [tree]})


class ReachCase(FirewallCase):
    def setUp(self):
        super().setUp()
        (firewall.Path(firewall.PROFILES) / "mars").write_text(PROFILES)
        firewall.Path(firewall.SETTINGS).write_text("ENABLED=yes\n")
        self.packages = "localsend openssh"
        self.links = [station()]
        self.iwd = iwd(("Home", "psk"), [("Home", "psk"), ("Cafe", "open"), ("Office", "psk")])
        self.router = ROUTER
        self.commands.answers |= {
            ("networkctl", "--json=short"): (0, lambda argv: json.dumps({"Interfaces": self.links})),
            ("busctl", "--auto-start=no"): (0, lambda argv: self.iwd),
            ("ip", "-j"): (0, lambda argv: json.dumps([{"lladdr": self.router}] if self.router else [{}])),
        }
        wait = mock.patch.object(networks, "ROUTER_ANSWERS_WITHIN_SECONDS", 0)
        wait.start()
        self.addCleanup(wait.stop)
        nudge = mock.patch.object(networks, "nudged", lambda router, interface: None)
        nudge.start()
        self.addCleanup(nudge.stop)
        self.keep("")

    def choose(self, trusted=(), apps=None, ports=(), rules=None):
        reach.write(reach.Choices({key: "x" for key in trusted}, apps or {}, list(ports), rules or {}))

    def send(self, verb, **given):
        return self.asked(f"{verb} {json.dumps(given)}\n")

    def kept(self):
        return json.loads(self.choices.read_text())

    def tables(self):
        return [given for argv, given in zip(self.commands.argvs, self.commands.inputs) if argv[0] == "nft"]

    def table(self):
        firewall.synced()
        return self.tables()[-1]

    def chain(self, name):
        return self.table().split(f"  chain {name} {{\n")[1].split("  }")[0]

    def actions(self):
        return [argv[2] for argv in self.commands.argvs if argv[0] == "pkcheck"]

    def rows(self):
        return {row["id"]: row for row in firewall.state(True)["rows"]}


class Table(ReachCase):
    def test_a_trusted_network_s_interface_goes_to_trusted_and_any_other_to_public(self):
        self.choose([HOME])
        self.assertIn('iifname { "wlan0" } goto trusted\n    goto public', self.chain("input"))
        self.choose([])
        self.assertNotIn("goto trusted", self.chain("input"))

    def test_mars_link_passes_on_public_networks_and_the_rest_is_dropped(self):
        self.choose([HOME])
        public = self.chain("public")
        self.assertIn("tcp th dport { 41000-41255 } accept", public)
        self.assertIn("tcp th dport { 53317 } drop", public)
        self.assertIn("tcp th dport { 22 } drop", public)
        self.assertNotIn("drop", self.chain("trusted"))

    def test_a_network_without_a_password_is_public_even_when_its_name_is_trusted(self):
        self.iwd = iwd(("Cafe", "open"))
        self.choose([CAFE])
        self.assertNotIn("goto trusted", self.chain("input"))

    def test_an_open_network_that_takes_a_trusted_one_s_name_is_public(self):
        self.iwd = iwd(("Home", "open"))
        self.choose([HOME])
        self.assertNotIn("goto trusted", self.chain("input"))

    def test_a_cable_is_known_by_its_router(self):
        self.links = [cable()]
        self.choose([CABLE])
        self.assertIn('{ "enp1s0" } goto trusted', self.chain("input"))
        self.router = "aa:bb:cc:dd:ee:02"
        self.assertNotIn("goto trusted", self.chain("input"))
        self.router = ""
        self.assertNotIn("goto trusted", self.chain("input"))

    def test_a_cable_with_no_router_is_public(self):
        self.links = [cable(gateway="")]
        self.choose(["", CABLE])
        self.assertNotIn("goto trusted", self.chain("input"))

    def test_this_computer_s_own_interfaces_count_as_trusted(self):
        self.links = [link("ap0", "wlan", WirelessLanInterfaceTypeString="ap"), link("wg0", "wireguard"),
                      link("docker0", "ether", Kind="bridge", AdministrativeState="unmanaged")]
        self.choose([])
        self.assertIn('iifname { "ap0", "docker0", "wg0" } goto trusted', self.chain("input"))

    def test_a_bridge_that_carries_the_cable_is_a_network(self):
        self.links = [{**cable("br0"), "Kind": "bridge"}]
        self.choose([])
        self.assertNotIn("goto trusted", self.chain("input"))

    def test_an_interface_nftables_cant_name_is_public(self):
        self.links = [link('x" } accept', "wireguard")]
        self.choose([])
        self.assertNotIn("goto trusted", self.chain("input"))
        self.assertNotIn('x"', self.table())

    def test_with_networkd_or_iwd_silent_every_network_is_public(self):
        self.choose([HOME])
        self.iwd = ""
        self.assertNotIn("goto trusted", self.chain("input"))
        self.commands.answers[("networkctl", "--json=short")] = (1, "")
        self.assertNotIn("goto trusted", self.chain("input"))

    def test_at_boot_no_service_is_asked_and_every_network_is_public(self):
        self.choose([HOME])
        self.assertEqual(firewall.main(["boot"]), 0)
        self.assertNotIn("goto trusted", self.tables()[-1])
        self.assertFalse([argv for argv in self.commands.argvs if argv[0] in ("networkctl", "busctl", "ip")])

    def test_a_rule_from_a_terminal_passes_before_an_app_closed_on_its_port(self):
        self.keep(tuple_line("allow tcp 22 0.0.0.0/0 any 192.168.1.0/24 in"))
        self.choose([])
        public = self.chain("public")
        self.assertLess(public.index("ip saddr 192.168.1.0/24 meta l4proto tcp th dport { 22 } accept"),
                        public.index("meta l4proto tcp th dport { 22 } drop"))

    def test_a_rule_the_table_cant_word_is_left_to_ufw(self):
        for fields in ("allow tcp 22;drop 0.0.0.0/0 any 0.0.0.0/0 in", "allow tcp 22 0.0.0.0/0 any ::1; in",
                       'allow tcp 22 0.0.0.0/0 any 0.0.0.0/0 in_a"b', "allow x{y 22 0.0.0.0/0 any 0.0.0.0/0 in"):
            with self.subTest(fields=fields):
                rule = firewall.parsed(tuple_line(fields), firewall.IPV4)
                self.assertTrue(rule is None or firewall.opening_of(rule) is None)

    def test_there_is_none_while_ufw_is_off_or_nobody_chose(self):
        self.assertNotIn("chain", self.table())
        self.choose([])
        self.assertIn("chain", self.table())
        firewall.Path(firewall.SETTINGS).write_text("ENABLED=no\n")
        self.assertNotIn("chain", self.table())

    def test_choices_that_cant_be_read_close_what_they_might_have_opened(self):
        self.choices.write_text("{")
        self.assertNotIn("goto trusted", self.chain("input"))
        self.assertIn("{ 53317 } drop", self.chain("public"))

    def test_a_port_ufw_still_allows_is_closed_on_public_once_the_choices_are_damaged(self):
        self.keep(tuple_line("allow tcp 8088 0.0.0.0/0 any 0.0.0.0/0 in", PORT))
        self.choices.write_text("{")
        self.assertIn("tcp th dport { 8088 } drop", self.chain("public"))
        self.assertIn("tcp th dport { 8088 } accept", self.chain("trusted"))

    def test_the_boot_s_table_takes_no_lock_and_asks_no_service(self):
        self.choose([HOME])
        with mock.patch.object(firewall, "locked", side_effect=AssertionError):
            self.assertEqual(firewall.main(["boot"]), 0)
        self.assertNotIn("goto trusted", self.tables()[-1])
        self.assertFalse([argv for argv in self.commands.argvs if argv[0] in ("networkctl", "busctl")])

    def test_an_interface_that_changes_meanwhile_is_looked_at_again(self):
        self.choose([])
        times = iter([1, 2, 2, 2])
        with mock.patch.object(networks, "links_changed_at", lambda: next(times)):
            self.assertEqual(firewall.main(["networks"]), 0)
        self.assertEqual(len(self.tables()), 2)


class Choosing(ReachCase):
    def setUp(self):
        super().setUp()
        self.choose([HOME])

    def test_opening_asks_the_open_action_and_closing_the_protect_one(self):
        self.assertEqual(self.send("reach", id="LocalSend", place="public", on=True), "ok")
        self.assertEqual(self.send("reach", id="LocalSend", place="public", on=False), "ok")
        self.assertEqual(self.actions(), [firewall.OPEN, firewall.PROTECT])

    def test_a_no_changes_nothing(self):
        self.authorized = False
        before = self.kept()
        for verb, given in (("reach", {"id": "SSH", "place": "public", "on": True}),
                            ("trust", {"id": "wifi:psk:" + b"Office".hex()}), ("untrust", {"id": HOME}),
                            ("allow", {"name": "", "ports": "80", "protocol": "tcp"})):
            with self.subTest(verb=verb):
                self.assertEqual(self.send(verb, **given), "denied")
        self.assertEqual((self.kept(), self.ufw_runs(), self.tables()), (before, [], []))

    def test_an_app_off_everywhere_leaves_ufw_and_comes_back(self):
        ssh = tuple_line("allow tcp 22 0.0.0.0/0 any 0.0.0.0/0 SSH - in")
        self.keep(ssh)
        self.assertEqual(self.send("reach", id="SSH", place="trusted", on=False), "ok")
        self.assertIn(["delete", "allow", "from", "any", "to", "any", "app", "SSH"], self.ufw_runs())
        self.keep("")
        self.commands.argvs.clear()
        self.assertEqual(self.send("reach", id="SSH", place="trusted", on=True), "ok")
        self.assertIn(["allow", "from", "any", "to", "any", "app", "SSH"], self.ufw_runs())

    def test_what_is_already_so_asks_nothing(self):
        self.assertEqual(self.send("reach", id="Mars Link", place="public", on=True), "ok")
        self.assertEqual(self.send("untrust", id=CABLE), "ok")
        self.assertEqual(self.actions(), [])

    def test_a_port_opens_on_trusted_networks_and_the_table_closes_it_before_ufw_allows_it(self):
        self.assertEqual(self.send("allow", name="Game", ports="27015-27030", protocol="both"), "ok")
        self.assertEqual(self.kept()["ports"], [
            {"id": "27015:27030/both", "name": "Game", "ports": "27015:27030", "protocol": "both",
             "trusted": True, "public": False}])
        allow = ["allow", "proto", "tcp", "from", "any", "to", "any", "port", "27015:27030", "comment", PORT]
        self.assertIn(allow, self.ufw_runs())
        run = [argv[:3] for argv in self.commands.argvs]
        self.assertLess(run.index(["nft", "-f", "-"]), run.index(["ufw", *allow[:2]]))
        self.assertIn("{ 27015-27030 } drop", self.tables()[0])

    def test_removing_a_port_leaves_ufw_before_the_table_forgets_it(self):
        self.choose([HOME], ports=[{"id": "80/tcp", "name": "", "ports": "80", "protocol": "tcp",
                                    "trusted": True, "public": False}])
        self.keep(tuple_line("allow tcp 80 0.0.0.0/0 any 0.0.0.0/0 in", PORT))
        self.assertEqual(self.send("remove", id="80/tcp"), "ok")
        run = [argv[:2] for argv in self.commands.argvs]
        self.assertLess(run.index(["ufw", "delete"]), run.index(["nft", "-f"]))
        self.assertEqual(self.kept()["ports"], [])

    def test_a_port_is_checked(self):
        for ports in ("0", "65536", "30-20", "1-2-3", "x", "", "80,443", "80;", " 80"):
            with self.subTest(ports=ports):
                self.assertEqual(self.send("allow", name="", ports=ports, protocol="tcp"),
                                 "Use a port from 1 to 65535, or a range like 27015-27030.")
        self.assertEqual(self.actions(), [])

    def test_a_port_already_in_the_list_is_refused(self):
        self.keep(OWN)
        self.send("allow", name="", ports="80", protocol="tcp")
        for ports, protocol in (("80", "tcp"), ("80", "both"), ("8088", "tcp")):
            with self.subTest(ports=ports, protocol=protocol):
                self.assertEqual(self.send("allow", name="", ports=ports, protocol=protocol),
                                 "That port is already in the list.")

    def test_defaults_put_every_row_back(self):
        self.choose([HOME], {"LocalSend": {"trusted": True, "public": True}}, rules={"port:8088": {
            "trusted": True, "public": False}})
        self.keep(OWN)
        self.assertEqual(self.send("defaults"), "ok")
        self.assertEqual((self.kept()["apps"], self.kept()["rules"]), ({}, {}))
        self.assertEqual(self.actions(), [firewall.OPEN])


class TerminalRules(ReachCase):
    def setUp(self):
        super().setUp()
        self.choose([])
        self.keep(OWN)

    def test_they_start_open_everywhere_and_close_without_ufw_losing_them(self):
        self.assertEqual((self.rows()["port:8088"]["trusted"], self.rows()["port:8088"]["public"]), (True, True))
        self.assertEqual(self.send("reach", id="port:8088", place="public", on=False), "ok")
        self.assertFalse(self.rows()["port:8088"]["public"])
        self.assertIn("{ 8088 } drop", self.chain("public"))
        self.assertIn("{ 8088 } accept", self.chain("trusted"))
        self.assertFalse([run for run in self.ufw_runs() if run[0] == "delete"])

    def test_one_the_table_cant_word_says_to_remove_it(self):
        self.keep(tuple_line("allow tcp 90 0.0.0.0/0 5000 0.0.0.0/0 in"))
        self.assertIn("Remove it instead", self.send("reach", id="port:90", place="public", on=False))

    def test_removing_deletes_by_ufw_s_numbers_from_the_last(self):
        self.ipv6(True)
        app = "".join(tuple_line(f"allow {proto} 53317 0.0.0.0/0 any 10.0.0.0/8 LocalSend - in")
                      for proto in ("tcp", "udp"))
        self.keep(app + OWN, tuple_line("allow tcp 8088 ::/0 any ::/0 in"))
        self.assertEqual(self.send("remove", id="port:8088"), "ok")
        self.assertEqual([run for run in self.ufw_runs() if "delete" in run],
                         [["--force", "delete", "4"], ["--force", "delete", "2"]])

    def test_removing_counts_the_rules_as_ufw_does(self):
        anywhere = "0.0.0.0/0"
        self.keep(tuple_line(f"allow tcp 139 {anywhere} any 192.168.1.0/24 - Samba in")
                  + tuple_line(f"allow tcp 445 {anywhere} any 192.168.1.0/24 Web - in")
                  + tuple_line(f"route:allow tcp 80 {anywhere} any 192.168.1.0/24 Web - in")
                  + tuple_line(f"allow tcp 8080 {anywhere} any {anywhere} in")
                  + tuple_line(f"deny tcp 23 {anywhere} any {anywhere} in"))
        self.assertEqual(self.send("remove", id="port:8080"), "ok")
        self.assertIn(["--force", "delete", "3"], self.ufw_runs())

    def test_a_rule_for_every_port_is_a_row_of_its_own_and_cant_be_closed(self):
        self.keep(tuple_line("allow any any 0.0.0.0/0 any 192.168.1.5 in")
                  + tuple_line("allow any any 0.0.0.0/0 any 0.0.0.0/0 in_virbr0"))
        rows = [key for key in self.rows() if key.startswith("port:any")]
        self.assertEqual(rows, ["port:any 192.168.1.5", "port:any anywhere virbr0"])
        for key in rows:
            self.assertIn("can't be closed", self.send("reach", id=key, place="public", on=False))
        self.assertNotIn('iifname "virbr0" drop', self.table())

    def test_mars_s_own_rules_cant_be_removed(self):
        self.keep(tuple_line("allow any 53 0.0.0.0/0 any 0.0.0.0/0 Mars%20Hotspot - in_ap0"))
        for key in ("app:Mars Hotspot", "Mars Link", "app:SSH", "port:9"):
            with self.subTest(key=key):
                self.assertEqual(self.send("remove", id=key), "That isn't in the list any more.")

    def test_a_rule_gone_from_ufw_takes_its_choice_with_it(self):
        self.send("reach", id="port:8088", place="public", on=False)
        self.keep("")
        self.send("trust", id=HOME)
        self.assertEqual(self.kept()["rules"], {})


class Networks(ReachCase):
    def setUp(self):
        super().setUp()
        self.choose([])

    def listed(self):
        return {network["name"] or network["kind"]: network for network in firewall.state(True)["networks"]}

    def test_the_joined_one_is_first_then_the_saved(self):
        listed = firewall.state(True)["networks"]
        self.assertEqual([(network["name"], network["current"], network["locked"]) for network in listed],
                         [("Home", True, ""), ("Cafe", False, "open"), ("Office", False, "")])

    def test_trusting_takes_a_network_that_is_here_and_can_be_trusted(self):
        self.assertEqual(self.send("trust", id=HOME), "ok")
        self.assertTrue(self.listed()["Home"]["trusted"])
        self.assertIn("goto trusted", self.tables()[-1])
        self.assertIn("password", self.send("trust", id=CAFE))
        self.assertIn("isn't saved", self.send("trust", id="wifi:psk:00"))
        self.assertIn("isn't saved", self.send("trust", id=""))

    def test_a_trusted_network_no_longer_here_can_still_be_untrusted(self):
        self.links = [cable()]
        self.assertEqual(self.send("trust", id=CABLE), "ok")
        self.links = []
        self.assertEqual(self.listed()["wired"]["router"], "192.168.1.1")
        self.assertEqual(self.send("untrust", id=CABLE), "ok")
        self.assertNotIn("wired", self.listed())

    def test_the_vpn_trusts_by_name_even_what_the_firewall_keeps_public(self):
        self.assertEqual(self.send("trust-wifi", name="Cafe"), "ok")
        self.assertFalse(self.listed()["Cafe"]["trusted"])
        self.assertEqual(self.asked("trusted {}\n"), 'ok {"decided":true,"wifi":["Cafe"]}')
        self.assertEqual(self.send("untrust-wifi", name="Cafe"), "ok")
        self.assertEqual(self.asked("trusted {}\n"), 'ok {"decided":true,"wifi":[]}')
        self.assertIn("isn't a saved", self.send("trust-wifi", name="Nowhere"))

    def test_the_networks_are_the_seat_s_alone_to_see(self):
        self.authorized = False
        self.assertEqual(self.asked("trusted {}\n"), "denied")
        self.assertIn('"networks":[]', self.asked("status\n"))


class Seeding(ReachCase):
    def test_the_first_choices_are_made_once_and_never_with_a_prompt(self):
        self.assertEqual(self.send("seed", wifi=["Office", "Gone"], current=True), "ok")
        self.assertEqual([entry["name"] for entry in self.kept()["trusted"]], ["Home", "Office"])
        self.assertFalse([argv for argv in self.commands.argvs if "--allow-user-interaction" in argv])
        self.assertEqual(self.send("seed", wifi=["Cafe"], current=True), "ok")
        self.assertEqual(len(self.kept()["trusted"]), 2)

    def test_the_network_joined_now_is_left_out_unless_asked_for(self):
        self.assertEqual(self.send("seed", wifi=[], current=False), "ok")
        self.assertEqual(self.kept()["trusted"], [])

    def test_it_waits_for_a_network_when_the_one_joined_is_to_be_trusted(self):
        self.links = []
        self.assertEqual(self.send("seed", wifi=[], current=True), firewall.NOT_JOINED)
        self.assertFalse(self.choices.exists())

    def test_someone_who_may_not_open_seeds_nothing(self):
        self.authorized = False
        self.assertEqual(self.send("seed", wifi=[], current=True), "denied")
        self.assertFalse(self.choices.exists())

    def test_until_then_the_list_says_everything_is_open(self):
        rows = self.rows()
        for app in ("Mars Link", "LocalSend", "SSH"):
            self.assertEqual((rows[app]["trusted"], rows[app]["public"]), (True, True), app)

    def test_a_change_before_then_makes_the_first_choices_and_asks_whom_opening_asks(self):
        self.assertEqual(self.send("reach", id="Mars Link", place="public", on=False), "ok")
        self.assertEqual(self.actions(), [firewall.OPEN])
        self.assertEqual([entry["id"] for entry in self.kept()["trusted"]], [HOME])
        self.assertFalse(self.kept()["apps"]["Mars Link"]["public"])

    def test_a_network_without_a_password_isnt_trusted_by_being_joined(self):
        self.iwd = iwd(("Cafe", "open"), [("Home", "psk"), ("Cafe", "open")])
        self.links = [station(ssid="Cafe")]
        self.assertEqual(self.send("seed", wifi=["Home"], current=True), "ok")
        self.assertEqual([entry["id"] for entry in self.kept()["trusted"]], [HOME])

    def test_ssh_stays_open_where_its_server_runs_on_a_network_that_ends_up_public(self):
        ssh = ("systemctl", "is-active")
        for running, current, kept in ((0, False, True), (3, False, False), (0, True, False)):
            with self.subTest(running=running, current=current):
                self.choices.unlink(missing_ok=True)
                self.commands.answers[ssh] = (running, "")
                self.assertEqual(self.send("seed", wifi=[], current=current), "ok")
                self.assertEqual("SSH" in self.kept()["apps"], kept)
                self.assertEqual("tcp th dport { 22 } accept" in self.chain("public"), kept)

    def test_a_first_turning_on_starts_with_no_network_trusted(self):
        self.running = False
        self.turned_on.unlink()
        self.assertEqual(self.asked("on\n"), "ok")
        self.assertEqual(self.kept()["trusted"], [])

    def test_a_first_turning_on_keeps_ssh_open_where_its_server_runs(self):
        ssh = ("systemctl", "is-active")
        closed = {"SSH": {"trusted": True, "public": False}}
        self.links = [cable()]
        for running, before, public in ((0, None, True), (3, None, False), (0, {}, True), (0, closed, False)):
            with self.subTest(running=running, before=before):
                self.choices.unlink(missing_ok=True)
                self.turned_on.unlink(missing_ok=True)
                if before is not None:
                    self.choose([], apps=before)
                self.keep(tuple_line("allow any 22/tcp 0.0.0.0/0 any 0.0.0.0/0 SSH - in"))
                self.commands.answers[ssh] = (running, "")
                self.assertEqual(self.run_main("apply")[0], 0)
                self.assertTrue(self.turned_on.exists())
                self.assertEqual(self.kept()["trusted"], [])
                self.assertEqual("tcp th dport { 22 } accept" in self.chain("public"), public)

    def test_an_image_built_in_a_container_starts_with_ssh_closed_on_public_networks(self):
        self.turned_on.unlink()
        self.commands.answers[("systemd-detect-virt", "-q")] = (0, "")
        self.commands.answers[("systemctl", "is-active")] = (0, "")
        self.assertEqual(self.run_main("apply")[0], 0)
        self.assertEqual(self.kept()["apps"], {})


class Hostile(ReachCase):
    def test_what_isnt_a_request_is_refused_and_nothing_runs(self):
        self.choose([])
        before = self.kept()
        for request in ("reach", "reach []", "reach {", 'reach {"id":1}', "status x", "on {}", "trust-wifi {}",
                        'reach {"id":"SSH","place":"x","on":true}', 'reach {"id":"SSH","place":"public","on":1}',
                        'allow {"name":"a\\nb","ports":"80","protocol":"tcp"}', 'allow {"ports":"80","protocol":"tcp"}',
                        'allow {"name":"","ports":"80","protocol":"icmp"}', "seed {}", "nope {}", "",
                        'seed {"wifi":[1],"current":true}', 'reach {"id":"' + "x" * 300 + '","place":"public","on":true}'):
            with self.subTest(request=request):
                self.assertEqual(self.asked(request + "\n"), firewall.NOT_A_REQUEST)
        self.assertEqual((self.kept(), self.ufw_runs(), self.actions()), (before, [], []))

    def test_a_check_by_someone_who_cant_read_the_choices_says_nothing_about_them(self):
        self.packages = "openssh"
        self.keep(tuple_line("allow tcp 8088 0.0.0.0/0 any 0.0.0.0/0 in", PORT)
                  + tuple_line("allow tcp 53317 0.0.0.0/0 any 10.0.0.0/8 LocalSend - in"))
        self.choose([HOME], apps={"SSH": {"trusted": False, "public": False}})
        self.choices.chmod(0)
        self.addCleanup(self.choices.chmod, 0o600)
        said = " ".join(step.text for step in firewall.changes(firewall.user_rules()))
        self.assertIn("stop allowing LocalSend", said)
        self.assertNotIn("8088", said)
        self.assertNotIn("SSH", said)

    def test_the_choices_are_root_s_alone_to_read(self):
        self.choose([HOME])
        self.assertEqual(self.choices.stat().st_mode & 0o777, 0o600)


class Units(unittest.TestCase):
    def test_the_packages_turn_on_what_apply_does(self):
        preset = (support.REPO / "pkg/90-mars-system.preset").read_text().split("\n")
        for unit in ("mars-firewall-boot.service", "mars-firewall-networks.service", "mars-firewall-networks.path"):
            self.assertIn(f"enable {unit}", preset)
            self.assertTrue((support.REPO / "root/etc/systemd/system" / unit).exists())
        script = (support.REPO / "pkg/mars-system.install").read_text()
        self.assertIn("mars-firewall-networks.path", script.split("_mars_sockets=", 1)[1].split('"')[1].split())


if __name__ == "__main__":
    unittest.main()
