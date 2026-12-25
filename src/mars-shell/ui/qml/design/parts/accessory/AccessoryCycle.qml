pragma ComponentBehavior: Bound
import QtQuick

Group {
    id: cycle

    required property AccessoryState accessory
    required property string control
    required property var modes
    required property var picked
    required property int atLeast
    property string asked

    readonly property var shown: pick.shown ?? []

    function same(one: var, other: var): bool {
        return !!one && !!other && one.length === other.length && one.every(key => other.includes(key))
    }
    function flipped(key: string): var {
        const keys = modes.map(mode => mode.key)
        return keys.filter(listed => listed === key ? !shown.includes(key) : shown.includes(listed))
    }
    function flip(key: string): void {
        if (pick.choose(flipped(key), (keys, done) => cycle.accessory.change(cycle.control, keys, done)))
            asked = key
    }

    HeldPick {
        id: pick
        oneAtATime: true
        inEffect: cycle.picked
        matches: (held, effect) => cycle.same(held, effect)
    }

    Repeater {
        model: cycle.modes
        SettingsRow {
            required property var modelData
            readonly property bool on: cycle.shown.includes(modelData.key)
            readonly property bool needed: on && cycle.shown.length <= cycle.atLeast
            objectName: cycle.accessory.objectPrefix + "." + cycle.control + "." + modelData.key
            title: modelData.name
            sub: cycle.asked === modelData.key ? cycle.accessory.trouble(cycle.control) : ""
            subTone: "danger"
            choice: true
            check: on
            clickable: !needed
            tip: needed ? `At least ${cycle.atLeast} stay on` : ""
            onClicked: cycle.flip(modelData.key)
        }
    }
}
