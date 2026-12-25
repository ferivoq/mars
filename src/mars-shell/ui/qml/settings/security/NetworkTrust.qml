pragma ComponentBehavior: Bound
import QtQuick

Segmented {
    id: trust

    required property SettingsPage page
    required property var network

    objectName: "firewall.trust." + (network.title ?? "")
    enabled: network.always_public === false
    choices: [{ key: "trusted", name: "Trusted" }, { key: "public", name: "Public" }]
    chosen: network.trusted ? "trusted" : "public"
    act: (key, done) => page.runFor(network.id, key === "trusted" ? "firewall.trust" : "firewall.untrust", { id: network.id }, done)
}
