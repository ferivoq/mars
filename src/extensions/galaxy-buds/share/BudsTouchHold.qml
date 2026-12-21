pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: hold

    required property BudsState buds

    readonly property var choices: buds.touchHold
    readonly property var noiseCycle: buds.noiseCycle

    BudsWords { id: words }

    Repeater {
        model: words.sides
        Column {
            id: side
            required property var modelData
            required property int index
            readonly property string key: modelData.key
            readonly property var cycle: hold.noiseCycle ? (hold.noiseCycle[key] ?? null) : null
            readonly property bool cycles: cycle !== null && !!hold.choices && hold.choices[key] === "noise"
            width: parent.width
            Header { first: side.index === 0; text: side.modelData.name }
            BudsChoices {
                width: parent.width
                buds: hold.buds
                control: "touch_hold_" + side.key
                options: hold.choices ? hold.choices.options[side.key] : []
                chosen: hold.choices ? hold.choices[side.key] : null
            }
            Header { visible: side.cycles; text: "Noise control switches between" }
            BudsCycle {
                width: parent.width
                visible: side.cycles
                buds: hold.buds
                control: "noise_cycle_" + side.key
                modes: hold.noiseCycle ? hold.noiseCycle.modes : []
                picked: side.cycle
                atLeast: hold.noiseCycle ? hold.noiseCycle.at_least : 0
            }
        }
    }
}
