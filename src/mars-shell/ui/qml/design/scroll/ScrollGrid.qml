pragma ComponentBehavior: Bound
import QtQuick

CellsView {
    id: scrollGrid

    property alias model: grid.model
    property alias delegate: grid.delegate
    property alias cellWidth: grid.cellWidth
    property alias cellHeight: grid.cellHeight
    property alias acceptedButtons: grid.acceptedButtons
    property real cellInset: 0

    flick: grid
    across: Math.max(1, Math.floor(grid.width / grid.cellWidth))

    function itemAt(index: int): Item { return grid.itemAtIndex(index) }

    function reveal(index: int): void { grid.positionViewAtIndex(index, GridView.Contain) }

    function cellsAt(x: real, y: real): var {
        return {
            first: Qt.point(Math.floor((x + cellInset) / cellWidth), Math.floor((y + cellInset) / cellHeight)),
            last: Qt.point(Math.ceil((x - cellInset) / cellWidth) - 1, Math.ceil((y - cellInset) / cellHeight) - 1),
        }
    }

    Elastic {
        anchors.fill: parent
        flickable: grid
        GridView {
            id: grid
            width: scrollGrid.width
            height: scrollGrid.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationEnabled: false
            cacheBuffer: Math.max(0, scrollGrid.height)
        }
    }

    ScrollIndicator { flickable: grid }
}
