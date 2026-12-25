pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: row

    property var choices: []
    property var chosen: null
    property var act: null
    readonly property var shown: hold.shown
    readonly property real gap: Tokens.controlGap
    readonly property real cellWidth: cells.count > 0 ? (width - (cells.count - 1) * gap) / cells.count : 0
    signal picked(var key)

    function pick(key: var): void {
        picked(key)
        if (act)
            hold.choose(key, act)
    }
    function followChoices(): void {
        order.follow(choices.map(each => each.key))
    }

    implicitWidth: cells.count * Tokens.roundChoice + Math.max(0, cells.count - 1) * gap
    implicitHeight: line.implicitHeight
    opacity: enabled ? 1 : Tokens.disabledAlpha
    onChoicesChanged: followChoices()
    Component.onCompleted: followChoices()

    HeldPick { id: hold; inEffect: row.chosen }
    KeyOrder { id: order }

    Row {
        id: line
        spacing: row.gap
        Repeater {
            id: cells
            model: order
            RoundChoice {
                id: cell
                required property string key
                readonly property var entry: row.choices.find(each => each.key === cell.key) ?? null
                objectName: "choice." + key
                width: row.cellWidth
                glyph: entry?.glyph ?? ""
                name: entry?.name ?? ""
                chosen: key === row.shown
                onPicked: if (!chosen) row.pick(key)
            }
        }
    }
}
