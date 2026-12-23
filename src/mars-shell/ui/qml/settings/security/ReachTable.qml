pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: table

    required property SettingsPage page
    required property var firewall
    required property bool onTrusted
    required property bool onPublic
    signal portAsked()

    readonly property var rows: firewall.rows ?? []
    readonly property list<string> keys: rows.map(row => row.id)
    readonly property var columns: [
        { key: "trusted", title: "Trusted networks", inUse: onTrusted },
        { key: "public", title: "Public and new", inUse: onPublic }
    ]
    readonly property bool switchable: !firewall.blocked

    width: parent ? parent.width : 0
    onKeysChanged: order.follow(keys)
    Component.onCompleted: order.follow(keys)

    KeyOrder { id: order }
    RowAccordion {
        id: accordion
        box: table.page.scroller
    }

    SwitchColumns {
        text: "Apps other devices can reach"
        columns: table.columns
    }
    SettingsGroup {
        Repeater {
            model: order
            SwitchColumnsRow {
                id: appRow
                required property string key
                readonly property var app: table.rows.find(row => row.id === appRow.key) ?? ({})
                objectName: "firewall.row." + key
                title: app.title ?? ""
                sub: app.about ?? ""
                columns: table.columns
                values: app
                switchable: table.switchable
                act: (place, on, done) => table.page.runFor(`${key}.${place}`, "firewall.reach", { id: key, place: place, on: on }, done)
                clickable: true
                expanded: accordion.opened === key
                onClicked: accordion.toggle(appRow, key)
                detail: Component {
                    SettingsRow {
                        nested: true
                        title: appRow.app.ports ?? ""
                        trail: appRow.app.removable ? removing : null
                        Component {
                            id: removing
                            Button {
                                objectName: "firewall.remove"
                                text: "Remove"
                                filled: true
                                enabled: !removal.running
                                onClicked: removal.run("", done => table.page.runFor(appRow.key, "firewall.remove", { id: appRow.key }, done))
                                InFlight { id: removal }
                            }
                        }
                    }
                }
            }
        }
        SettingsRow {
            title: "Allow a port"
            sub: "For a server or a game that isn’t listed"
            trail: Component {
                Button {
                    objectName: "firewall.allow"
                    text: "Add…"
                    filled: true
                    onClicked: table.portAsked()
                }
            }
        }
        SettingsRow {
            visible: table.firewall.changed === true
            title: "Restore defaults"
            sub: "Ports you added stay in the list"
            trail: Component {
                Button {
                    objectName: "firewall.defaults"
                    text: "Restore"
                    filled: true
                    enabled: !restoring.running
                    onClicked: restoring.run("", done => table.page.run("firewall.defaults", {}, done))
                    InFlight { id: restoring }
                }
            }
        }
    }
}
