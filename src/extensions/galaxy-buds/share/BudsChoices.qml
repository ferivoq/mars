pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Group {
    id: choices

    required property BudsState buds
    required property string control
    required property var options
    required property var chosen
    property var asked: null

    function choose(key: var): void {
        if (pick.choose(key, (value, done) => choices.buds.change(choices.control, value, done)))
            asked = key
    }

    visible: options.length > 0

    HeldPick {
        id: pick
        oneAtATime: true
        inEffect: choices.chosen
    }

    Repeater {
        model: choices.options
        SettingsRow {
            required property var modelData
            objectName: "buds." + choices.control + "." + modelData.key
            title: modelData.name
            sub: modelData.key === choices.asked ? choices.buds.trouble(choices.control) : ""
            subTone: "danger"
            choice: true
            check: modelData.key === pick.shown
            clickable: true
            onClicked: choices.choose(modelData.key)
        }
    }
}
