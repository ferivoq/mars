pragma ComponentBehavior: Bound
import QtQuick

Tint {
    id: choiceTint

    property bool taking: false
    property bool chosen: false
    property bool hovered: false
    property bool cursor: false

    Concentric.minimum: Tokens.control
    radius: Concentric.largest
    level: hovered ? Tokens.hover : 0
    firm: chosen ? Tokens.selected : cursor ? Tokens.hover : 0

    Loader {
        anchors.fill: parent
        active: choiceTint.taking
        sourceComponent: DropTint {}
    }
}
