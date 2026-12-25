pragma ComponentBehavior: Bound
import QtQuick

FocusScope {
    id: tile

    property bool chosen: false
    property real pictureHeight: 132
    property alias picture: pictureBox.data
    property alias words: wordsBox.data
    readonly property real pad: 12
    readonly property real pictureGap: 10
    signal clicked()

    implicitHeight: pictureHeight + pictureGap + wordsBox.height + 2 * pad
    activeFocusOnTab: true
    Accessible.onPressAction: tile.clicked()
    Keys.onPressed: event => {
        if (ListKeys.activates(event)) {
            event.accepted = true
            tile.clicked()
        }
    }

    RoundedBox {
        id: ground
        anchors.fill: parent
        Concentric.minimum: Tokens.control
        color: Theme.alpha(Theme.fg, tile.chosen ? Tokens.fill : hover.hovered ? Tokens.hover : 0)
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    Item {
        id: pictureBox
        x: tile.pad
        y: tile.pad
        width: tile.width - 2 * tile.pad
        height: tile.pictureHeight
    }
    Column {
        id: wordsBox
        x: tile.pad
        y: tile.pad + tile.pictureHeight + tile.pictureGap
        width: tile.width - 2 * tile.pad
    }
    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    TapHandler {
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: tile.clicked()
    }
    Item {
        id: ringed
        anchors.fill: parent
        anchors.margins: Tokens.focusRingWidth
    }
    FocusRing {
        visible: tile.activeFocus
        around: ringed
        cornerRadius: ground.radius - Tokens.focusRingWidth
    }
}
