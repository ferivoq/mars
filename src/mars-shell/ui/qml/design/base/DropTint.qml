pragma ComponentBehavior: Bound
import QtQuick

RoundedBox {
    id: dropTint

    property bool cueing: false

    Concentric.minimum: Tokens.control
    radius: Concentric.largest
    color: Theme.alpha(Theme.accent, Tokens.dropTintHot)
    border.width: Tokens.dropEdge
    border.color: Theme.alpha(Theme.accent, Tokens.dropEdgeAlpha)

    SequentialAnimation {
        running: dropTint.cueing
        onStopped: dropTint.opacity = 1
        NumberAnimation { target: dropTint; property: "opacity"; to: Tokens.dropCueAlpha; duration: Tokens.stateMs }
        NumberAnimation { target: dropTint; property: "opacity"; to: 1; duration: Tokens.stateMs }
    }
}
