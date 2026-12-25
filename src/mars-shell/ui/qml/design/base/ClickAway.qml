pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: away

    property Item from: null
    property bool watching: false
    readonly property int aboveEverything: 1001
    signal clicked()

    parent: from?.Window.window?.contentItem ?? null
    anchors.fill: parent
    z: aboveEverything
    visible: watching

    PointHandler {
        enabled: away.watching
        acceptedButtons: Qt.AllButtons
        onActiveChanged: {
            if (active && away.from && !away.from.contains(away.from.mapFromItem(away, point.position)))
                away.clicked()
        }
    }
}
