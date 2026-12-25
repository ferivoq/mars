pragma ComponentBehavior: Bound
import QtQuick

StageTile {
    id: tile

    readonly property real frameShare: 0.62
    readonly property real frameHeightShare: 0.8
    readonly property real frameCorner: 12

    implicitWidth: 116
    Accessible.role: Accessible.Button
    Accessible.name: "Pair a phone or tablet"

    picture: DashedBox {
        radius: tile.frameCorner
        width: Math.round(height * tile.frameShare)
        height: Math.round(tile.pictureHeight * tile.frameHeightShare)
        anchors.horizontalCenter: parent?.horizontalCenter
        anchors.bottom: parent?.bottom
        Glyph {
            anchors.centerIn: parent
            text: Tokens.glyphPlus
            color: Theme.accent
        }
    }
    words: Txt {
        width: parent?.width ?? 0
        horizontalAlignment: Text.AlignHCenter
        role: "accent"
        text: "Pair new"
    }
}
