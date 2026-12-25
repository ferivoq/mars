pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: lift

    property bool fingers: true
    property var takes: null
    property bool held: false
    readonly property bool active: mouse.active || touch.active
    signal passed(point at)

    anchors.fill: parent

    MouseArea {
        anchors.fill: parent
        onPressed: press => {
            const at = Qt.point(press.x, press.y)
            press.accepted = false
            lift.held = lift.takes === null || lift.takes(at)
            if (!lift.held)
                lift.passed(at)
        }
    }
    PointHandler { onActiveChanged: if (!active) lift.held = false }
    DragHandler {
        id: mouse
        target: null
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        enabled: active || lift.held
        onActiveChanged: if (!active) lift.held = false
    }
    DragHandler {
        id: touch
        target: null
        acceptedDevices: PointerDevice.TouchScreen
        enabled: lift.fingers
    }
}
