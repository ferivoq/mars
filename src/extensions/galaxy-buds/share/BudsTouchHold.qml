pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: hold

    required property AccessoryState buds

    readonly property var choices: buds.control("touch_hold")
    readonly property var noiseCycle: buds.control("noise_cycle")

    BudsWords { id: words }

    Repeater {
        model: words.sides
        Column {
            id: side
            required property var modelData
            required property int index
            readonly property string key: modelData.key
            readonly property var cycle: hold.noiseCycle ? (hold.noiseCycle[key] ?? null) : null
            readonly property var choice: hold.choices ? hold.choices[key] : null
            readonly property bool cycles: cycle !== null && !!choice && choice.chosen === "noise"
            width: parent.width
            Header { first: side.index === 0; text: side.modelData.name }
            AccessoryChoices {
                width: parent.width
                accessory: hold.buds
                control: "touch_hold_" + side.key
                choice: side.choice
            }
            Header { visible: side.cycles; text: "Noise control switches between" }
            AccessoryCycle {
                width: parent.width
                visible: side.cycles
                accessory: hold.buds
                control: "noise_cycle_" + side.key
                modes: hold.noiseCycle ? hold.noiseCycle.modes : []
                picked: side.cycle
                atLeast: hold.noiseCycle ? hold.noiseCycle.at_least : 0
            }
        }
    }
}
