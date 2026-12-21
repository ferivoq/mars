pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Row {
    id: line

    required property var levels
    required property var charging

    readonly property var parts: [
        { key: "left", name: "Left" },
        { key: "right", name: "Right" },
        { key: "case", name: "Case" }
    ]

    function levelOf(key: string): var {
        return levels[key] ?? null
    }

    visible: parts.some(part => line.levelOf(part.key) !== null)
    spacing: Kit.tokens.groupGap

    Repeater {
        model: line.parts
        Row {
            id: part
            required property var modelData
            readonly property var level: line.levelOf(modelData.key)
            readonly property bool charges: !!line.charging[modelData.key]
            objectName: "buds.battery." + modelData.key
            visible: level !== null
            spacing: Kit.tokens.controlGap
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                text: part.modelData.name
                color: Kit.theme.alpha(Kit.theme.fg, Kit.tokens.secondaryAlpha)
            }
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                text: part.level !== null ? part.level + "%" : ""
                num: true
            }
            Glyph {
                anchors.verticalCenter: parent.verticalCenter
                visible: part.charges
                text: Kit.tokens.glyphBolt
            }
            TipHover { text: part.charges ? "Charging" : "" }
        }
    }
}
