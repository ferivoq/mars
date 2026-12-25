pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: selection

    required property bool shown
    required property point anchor
    required property point reach
    required property real dimAlpha

    readonly property real screenScale: Screen.width > 0 && width > 0 ? Screen.width / width : 1
    readonly property real labelPad: 3
    readonly property real labelGap: 2
    readonly property real labelCorner: 3
    readonly property bool drawing: anchor.x >= 0
    readonly property rect hole: drawing ? Qt.rect(Math.min(anchor.x, reach.x), Math.min(anchor.y, reach.y),
        Math.abs(reach.x - anchor.x), Math.abs(reach.y - anchor.y)) : Qt.rect(0, 0, 0, 0)

    opacity: Math.max(0, fade.value)
    visible: opacity > 0.01

    Spring { id: fade; feel: Feels.fade; target: selection.shown ? 1 : 0 }

    Rectangle { width: parent.width; height: selection.hole.y; color: Theme.alpha(Theme.bg, selection.dimAlpha) }
    Rectangle {
        y: selection.hole.y + selection.hole.height
        width: parent.width
        height: parent.height - y
        color: Theme.alpha(Theme.bg, selection.dimAlpha)
    }
    Rectangle {
        y: selection.hole.y
        width: selection.hole.x
        height: selection.hole.height
        color: Theme.alpha(Theme.bg, selection.dimAlpha)
    }
    Rectangle {
        x: selection.hole.x + selection.hole.width
        y: selection.hole.y
        width: parent.width - x
        height: selection.hole.height
        color: Theme.alpha(Theme.bg, selection.dimAlpha)
    }
    Rectangle {
        visible: selection.drawing
        x: selection.hole.x
        y: selection.hole.y
        width: selection.hole.width
        height: selection.hole.height
        color: "transparent"
        border.width: 1
        border.color: Theme.accent
    }
    RoundedBox {
        visible: selection.drawing && selection.hole.width > 0
        x: selection.hole.x + selection.hole.width - width
        y: Math.min(selection.hole.y + selection.hole.height + selection.labelGap, selection.height - height)
        width: sizeText.implicitWidth + 2 * selection.labelPad
        height: sizeText.implicitHeight + selection.labelPad
        radius: selection.labelCorner
        color: Theme.alpha(Theme.bg, Tokens.glassAlpha)
        Txt {
            id: sizeText
            anchors.centerIn: parent
            role: "caption"
            mono: true
            text: `${Math.round(selection.hole.width * selection.screenScale)} \u00d7 ${Math.round(selection.hole.height * selection.screenScale)}`
        }
    }
}
