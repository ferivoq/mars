pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: finder

    required property var camera
    property bool accepted: false
    readonly property string code: feed.code
    readonly property bool showing: feed.showing
    readonly property real aspect: 4 / 3
    readonly property real aimShare: 0.62
    readonly property real foundScale: 0.8
    readonly property real aimSide: Math.round(height * aimShare)
    signal turnOnAsked()

    implicitHeight: Math.round(width / aspect)

    Spring { id: found; feel: Feels.snap; target: finder.code !== "" ? 1 : 0 }

    DarkStage {
        id: ground
        anchors.fill: parent
        Concentric.minimum: Tokens.control
    }
    VideoFeed {
        id: feed
        anchors.fill: parent
        source: finder.camera.selected && !finder.camera.off ? `camera:${finder.camera.selected}` : ""
        readsCodes: true
        mirror: true
        fill: true
        split: 1
        Concentric.minimum: Tokens.control
        radius: Concentric.largest
    }
    CornerMarks {
        visible: feed.showing
        area: Qt.rect((finder.width - finder.aimSide) / 2, (finder.height - finder.aimSide) / 2, finder.aimSide, finder.aimSide)
        scale: 1 - (1 - finder.foundScale) * found.value
        color: finder.accepted ? Theme.accent : ground.ink
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    CameraWaiting {
        anchors.centerIn: parent
        width: parent.width - 2 * Tokens.pad
        visible: !feed.showing
        camera: finder.camera
        ink: ground.ink
        onTurnOnAsked: finder.turnOnAsked()
    }
}
