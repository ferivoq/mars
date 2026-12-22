pragma ComponentBehavior: Bound
import QtQuick

Tint {
    id: choiceTint

    property bool taking: false
    property bool cueing: false
    property bool chosen: false
    property bool hovered: false
    property bool cursor: false
    property bool ringed: false

    Concentric.minimum: Tokens.control
    radius: Concentric.largest
    level: hovered ? Tokens.hover : 0
    border.width: ringed ? Tokens.focusRingWidth : 0
    border.color: Theme.alpha(Theme.fg, Tokens.focusRingAlpha)
    firm: chosen ? Tokens.selected : cursor ? Tokens.hover : 0

    Loader {
        anchors.fill: parent
        active: choiceTint.taking
        sourceComponent: DropTint { cueing: choiceTint.cueing }
    }
}
