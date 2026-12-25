pragma ComponentBehavior: Bound
import QtQuick

Group {
    id: choices

    required property AccessoryState accessory
    required property string control
    required property var choice
    property var asked: null

    readonly property var options: choice ? choice.options : []

    function choose(key: var): void {
        if (pick.choose(key, (value, done) => choices.accessory.change(choices.control, value, done)))
            asked = key
    }

    visible: options.length > 0

    HeldPick {
        id: pick
        oneAtATime: true
        inEffect: choices.choice ? choices.choice.chosen : null
    }

    Repeater {
        model: choices.options
        SettingsRow {
            required property var modelData
            objectName: choices.accessory.objectPrefix + "." + choices.control + "." + modelData.key
            title: modelData.name
            sub: modelData.key === choices.asked ? choices.accessory.trouble(choices.control) : ""
            subTone: "danger"
            choice: true
            check: modelData.key === pick.shown
            clickable: true
            onClicked: choices.choose(modelData.key)
        }
    }
}
