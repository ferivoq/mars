pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: cover

    required property url picture
    required property int wide
    readonly property real tallShare: 1.4
    readonly property real cornerShare: 0.16
    readonly property real glyphShare: 0.5
    readonly property real corner: Math.round(wide * cornerShare)

    implicitWidth: wide
    implicitHeight: Math.round(wide * tallShare)

    RoundedBox {
        anchors.fill: parent
        visible: !shown.showing
        radius: cover.corner
        color: Theme.alpha(Theme.fg, Tokens.fill)
        Glyph {
            anchors.centerIn: parent
            text: Tokens.glyphGame
            font.pixelSize: Math.round(cover.wide * cover.glyphShare)
            color: Theme.alpha(Theme.fg, Tokens.quietAlpha)
        }
    }
    RoundImage {
        id: shown
        anchors.fill: parent
        source: cover.picture
        radius: cover.corner
    }
}
