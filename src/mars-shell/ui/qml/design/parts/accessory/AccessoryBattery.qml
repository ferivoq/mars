pragma ComponentBehavior: Bound
import QtQuick

Row {
    id: line

    required property var levels
    required property var charging
    required property string objectPrefix

    readonly property var parts: [
        { key: "single", name: "Battery" },
        { key: "left", name: "Left" },
        { key: "right", name: "Right" },
        { key: "case", name: "Case" }
    ]
    readonly property bool known: parts.some(part => line.levelOf(part.key) !== null)

    function levelOf(key: string): var {
        return levels[key] ?? null
    }

    visible: known
    spacing: Tokens.groupGap

    Repeater {
        model: line.parts
        Row {
            id: part
            required property var modelData
            readonly property var level: line.levelOf(modelData.key)
            readonly property bool charges: !!line.charging[modelData.key]
            objectName: line.objectPrefix + ".battery." + modelData.key
            visible: level !== null
            spacing: Tokens.controlGap
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                text: part.modelData.name
                color: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
            }
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                text: part.level !== null ? part.level + "%" : ""
                num: true
            }
            Glyph {
                anchors.verticalCenter: parent.verticalCenter
                visible: part.charges
                text: Tokens.glyphBolt
            }
            TipHover { text: part.charges ? "Charging" : "" }
        }
    }
}
