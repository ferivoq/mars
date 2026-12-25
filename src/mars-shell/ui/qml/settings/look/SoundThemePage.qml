pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: themePage

    required property var themes
    required property string chosen
    required property var act

    name: "theme"
    title: "Theme"

    HeldPick { id: themePick; inEffect: themePage.chosen }

    SettingsGroup {
        Repeater {
            model: themePage.themes
            SettingsRow {
                required property var modelData
                choice: true
                title: modelData.name
                check: themePick.shown === modelData.key
                clickable: true
                onClicked: themePick.choose(modelData.key, themePage.act)
            }
        }
    }
}
