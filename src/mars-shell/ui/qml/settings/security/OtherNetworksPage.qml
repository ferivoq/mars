pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: others

    required property SettingsPage page
    required property var networks
    readonly property list<string> keys: networks.map(network => network.id)

    name: "networks"
    title: "Other networks"
    onKeysChanged: order.follow(keys)
    Component.onCompleted: order.follow(keys)

    KeyOrder { id: order }

    SettingsGroup {
        Repeater {
            model: order
            SettingsRow {
                id: row
                required property string key
                readonly property var network: others.networks.find(network => network.id === row.key) ?? ({})
                title: network.title ?? ""
                sub: network.about ?? ""
                trail: Component {
                    NetworkTrust {
                        page: others.page
                        network: row.network
                    }
                }
            }
        }
    }
    Footer { text: "Networks you haven’t joined yet start as public." }
}
