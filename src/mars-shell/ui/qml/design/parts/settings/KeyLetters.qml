pragma ComponentBehavior: Bound
import QtQuick

RoundedBox {
    id: board

    required property var rows

    readonly property real unitsAcross: 15
    readonly property int rowCount: 4
    readonly property real pad: 10
    readonly property real gap: 3
    readonly property var rowStarts: [0, 1.5, 1.75, 2.25]
    readonly property int wideRow: 1
    readonly property int wideKey: 12
    readonly property real wideKeyUnits: 1.5
    readonly property var blankKeys: [
        { row: 0, at: 13, units: 2, letter: "" },
        { row: 1, at: 0, units: 1.5, letter: "" },
        { row: 2, at: 0, units: 1.75, letter: "" },
        { row: 2, at: 12.75, units: 2.25, letter: "" },
        { row: 3, at: 0, units: 2.25, letter: "" },
        { row: 3, at: 12.25, units: 2.75, letter: "" }
    ]
    readonly property real unit: (width - 2 * pad + gap) / unitsAcross
    readonly property var keys: rows.reduce((keys, letters, row) => keys.concat(letters.map((letter, place) => board.key(letter, row, place))), blankKeys)

    function key(letter: string, row: int, place: int): var {
        return {
            row: row,
            at: rowStarts[row] + place,
            units: row === wideRow && place === wideKey ? wideKeyUnits : 1,
            letter: letter
        }
    }

    implicitHeight: rowCount * unit - gap + 2 * pad
    radius: Tokens.controlCorner(Tokens.fieldHeight)
    color: Theme.alpha(Theme.fg, Tokens.hover)

    Repeater {
        model: board.keys
        RoundedBox {
            id: cap
            required property var modelData
            x: board.pad + cap.modelData.at * board.unit
            y: board.pad + cap.modelData.row * board.unit
            width: cap.modelData.units * board.unit - board.gap
            height: board.unit - board.gap
            radius: Tokens.smallCorner(height)
            color: Theme.alpha(Theme.fg, cap.modelData.letter !== "" ? Tokens.fill : Tokens.hover)
            Txt {
                anchors.centerIn: parent
                text: cap.modelData.letter
                size: Tokens.caption
            }
        }
    }
}
