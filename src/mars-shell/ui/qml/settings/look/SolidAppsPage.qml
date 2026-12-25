pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: solid

    required property var apps
    required property var change
    required property var offer
    required property var toggleKeys

    readonly property list<string> classes: apps.map(app => app.class)

    name: "solid"
    title: "Always solid"

    SettingsGroup {
        Repeater {
            model: solid.apps
            SettingsRow {
                id: appRow
                required property var modelData
                title: appRow.modelData.name
                iconNames: appRow.modelData.icon !== "" ? [appRow.modelData.icon] : null
                lead: Tokens.glyphApps
                trail: Component {
                    Button {
                        text: "Remove"
                        filled: true
                        onClicked: solid.change(solid.classes.filter(app => app !== appRow.modelData.class))
                    }
                }
            }
        }
        SettingsRow {
            id: addRow
            title: "Add app…"
            titleColor: Theme.accent
            clickable: true
            onClicked: solid.offer(addRow)
        }
    }
    Footer {
        text: "Apps here never show the desk through. Most games already draw a solid picture, so they don’t need adding."
    }
    Gap { visible: solid.toggleKeys.length > 0 }
    SettingsGroup {
        visible: solid.toggleKeys.length > 0
        SettingsRow {
            title: "Just one window"
            sub: "Makes the window you’re using solid, or see-through again."
            trail: Component {
                KeyCombos {
                    combos: solid.toggleKeys
                }
            }
        }
    }
}
