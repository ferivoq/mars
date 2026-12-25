"""The networks this computer is on, for /usr/lib/mars/root/firewall: which interface is on which
network, what tells that network from every other, and which Wi-Fi networks are saved.

A helper imports this from its own folder, as mars_socket.py (beside this file) says. It is never
run on its own, and only reads.

A network's id is what an impostor can't have as well:
  wifi:TYPE:HEX   iwd's type (psk, 8021x, open) and the name's bytes as hex. A name alone is
                  anyone's to use; iwd joins a saved psk or 8021x network only once it has proved
                  the password or certificate. An open one proves nothing: it is "locked", public
                  whatever anyone chose.
  wired:MAC       a cable's router, by its hardware address. Weaker (an address can be copied by
                  who holds the cable's other end), and all a cable has. No router, no id: locked.
Mobile broadband is an operator's network of strangers: locked.

networkctl names the interfaces and their routes, iwd's D-Bus tree the Wi-Fi network and its type
(networkctl knows the name, not whether it has a password). Every other interface (the hotspot's
ap0, a VPN's, a container's bridge) is no network but this computer's own: "own". A bridge or
bond networkd was told to configure, with a router on it, carries a cable: a network.
"""

import json
import os
import re
import socket
import subprocess
import time
from typing import NamedTuple

IWD = "net.connman.iwd"
NETWORKD = "systemd-networkd.service"
LINKS = "/run/systemd/netif/links"
STATION = "station"
NO_PASSWORD, NO_ROUTER, MOBILE, UNKNOWN = "open", "no_router", "mobile", "unknown"
WIFI, WIRED = "wifi", "wired"
PROVEN_TYPES = ("psk", "8021x")
CABLE_KINDS = ("bridge", "bond", "team", "vlan")
ROUTER_ANSWERS_WITHIN_SECONDS = 1.0
ROUTER_ASKED_AGAIN_SECONDS = 0.1
DISCARD_PORT = 9
ANSWER_WITHIN_SECONDS = 10
MAC = re.compile(r"[0-9a-f]{2}(:[0-9a-f]{2}){5}")
FAMILIES = {socket.AF_INET: "-4", socket.AF_INET6: "-6"}


class Network(NamedTuple):
    id: str                 # "" for one nothing tells apart
    kind: str               # wifi, wired, mobile
    name: str               # a Wi-Fi network's; "" for the others
    router: str = ""        # a cable's router, by address
    interface: str = ""     # the one on it now, "" for a saved network
    locked: str = ""        # why it is always public: open, no_router, mobile, unknown


class Here(NamedTuple):
    networks: list[Network]     # joined now
    own: list[str]              # interfaces that are this computer's own


def said(argv: list[str]) -> str:
    """What argv printed, "" when it failed or took too long."""
    try:
        run = subprocess.run(argv, capture_output=True, text=True, check=False,
                             timeout=ANSWER_WITHIN_SECONDS)
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return run.stdout if run.returncode == 0 else ""


def parsed(text: str) -> object:
    try:
        return json.loads(text)
    except ValueError:
        return None


def networkd_runs_here() -> bool:
    """Networks are told apart through networkd; a machine set up another way has none."""
    enabled = subprocess.run(["systemctl", "is-enabled", "-q", NETWORKD], capture_output=True,
                             check=False)
    return enabled.returncode == 0


def interfaces() -> list[dict]:
    listed = parsed(said(["networkctl", "--json=short", "status"]))
    found = listed.get("Interfaces") if isinstance(listed, dict) else None
    return [link for link in found or [] if isinstance(link, dict) and link.get("Name")]


def iwd_objects() -> dict[str, dict]:
    """iwd's D-Bus tree: {path: {interface: {property: value}}}. Asking never starts iwd."""
    answer = parsed(said(["busctl", "--auto-start=no", "--json=short", "call", IWD, "/",
                          "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"]))
    try:
        tree = answer["data"][0]
        return {path: {interface.removeprefix(f"{IWD}."): {name: value["data"]
                                                           for name, value in properties.items()}
                       for interface, properties in interfaces.items()}
                for path, interfaces in tree.items()}
    except (TypeError, KeyError, IndexError, AttributeError):
        return {}


def wifi_network(name: str, kind: str, interface: str = "") -> Network:
    if kind in PROVEN_TYPES:
        locked = ""
    else:
        locked = NO_PASSWORD if kind == "open" else UNKNOWN
    return Network(f"wifi:{kind}:{name.encode('utf-8', 'surrogatepass').hex()}", WIFI, name,
                   interface=interface, locked=locked)


def saved_wifi(objects: dict[str, dict]) -> list[Network]:
    known = [held["KnownNetwork"] for held in objects.values() if "KnownNetwork" in held]
    return sorted((wifi_network(entry.get("Name", ""), entry.get("Type", ""))
                   for entry in known if entry.get("Name")), key=lambda network: network.name.casefold())


def joined_wifi(interface: str, objects: dict[str, dict]) -> Network:
    for held in objects.values():
        if held.get("Device", {}).get("Name") == interface and "Station" in held:
            on = objects.get(held["Station"].get("ConnectedNetwork", ""), {}).get("Network", {})
            if on.get("Name"):
                return wifi_network(on["Name"], on.get("Type", ""), interface)
    return Network("", WIFI, "", interface=interface, locked=UNKNOWN)


def router_of(link: dict) -> str:
    """The address of the router its default route goes to, IPv4's first."""
    routes = [route for route in link.get("Routes") or []
              if route.get("DestinationPrefixLength") == 0 and route.get("Gateway")]
    for family in FAMILIES:
        for route in routes:
            if route.get("Family") == family:
                try:
                    return socket.inet_ntop(family, bytes(route["Gateway"]))
                except (ValueError, TypeError):
                    continue
    return ""


def neighbour(router: str, interface: str) -> str:
    family = FAMILIES[socket.AF_INET6 if ":" in router else socket.AF_INET]
    listed = parsed(said(["ip", "-j", family, "neigh", "show", router, "dev", interface]))
    for entry in listed if isinstance(listed, list) else []:
        if MAC.fullmatch(str(entry.get("lladdr", ""))):
            return entry["lladdr"]
    return ""


def nudged(router: str, interface: str) -> None:
    """One empty datagram to the router, so the kernel asks for its hardware address."""
    family = socket.AF_INET6 if ":" in router else socket.AF_INET
    try:
        with socket.socket(family, socket.SOCK_DGRAM) as asking:
            scope = (0, socket.if_nametoindex(interface)) if family == socket.AF_INET6 else ()
            asking.sendto(b"", (router, DISCARD_PORT, *scope))
    except OSError:
        return


def router_mac(router: str, interface: str) -> str:
    """The router's hardware address, waited for a moment when the kernel doesn't hold it yet."""
    found = neighbour(router, interface)
    if found:
        return found
    nudged(router, interface)
    until = time.monotonic() + ROUTER_ANSWERS_WITHIN_SECONDS
    while not found and time.monotonic() < until:
        time.sleep(ROUTER_ASKED_AGAIN_SECONDS)
        found = neighbour(router, interface)
    return found


def joined_cable(link: dict) -> Network | None:
    """The cable's network; None while it has no carrier."""
    if link.get("CarrierState") not in ("carrier", "degraded-carrier"):
        return None
    router = router_of(link)
    mac = router_mac(router, link["Name"]) if router else ""
    return Network(f"wired:{mac}" if mac else "", WIRED, "", router, link["Name"],
                   "" if mac else NO_ROUTER)


def is_cable(link: dict) -> bool:
    if link.get("Type") != "ether":
        return False
    kind = link.get("Kind")
    if not kind:
        return True
    return kind in CABLE_KINDS and link.get("AdministrativeState") != "unmanaged" \
        and bool(router_of(link))


def here(objects: dict[str, dict]) -> Here:
    networks, own = [], []
    for link in interfaces():
        name = link["Name"]
        if link.get("Type") == "wlan" and link.get("WirelessLanInterfaceTypeString") == STATION:
            if link.get("SSID"):
                networks.append(joined_wifi(name, objects))
        elif link.get("Type") == "wwan":
            networks.append(Network("", MOBILE, "", interface=name, locked=MOBILE))
        elif is_cable(link):
            cable = joined_cable(link)
            if cable:
                networks.append(cable)
        else:
            own.append(name)
    return Here(networks, own)


def links_changed_at() -> int:
    """When networkd last wrote what an interface is doing (it renames a file into LINKS)."""
    try:
        return os.stat(LINKS).st_mtime_ns
    except OSError:
        return 0
