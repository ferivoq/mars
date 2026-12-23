pragma ComponentBehavior: Bound
import QtQuick

CellsView {
    id: scrollList

    property alias model: list.model
    property alias delegate: list.delegate
    property alias header: list.header
    property alias footer: list.footer
    property alias spacing: list.spacing
    property alias indent: list.leftMargin
    property alias reuseItems: list.reuseItems
    property alias acceptedButtons: list.acceptedButtons
    property real rowHeight: 0
    readonly property alias contentHeight: list.contentHeight
    readonly property real indicatorRoom: indicator.room

    flick: list

    function toTop(): void {
        list.positionViewAtBeginning()
        list.contentY = list.originY
    }

    function itemAt(index: int): Item { return list.itemAtIndex(index) }

    function reveal(index: int): void { list.positionViewAtIndex(index, ListView.Contain) }

    function scrollBy(travel: real): void {
        const last = list.originY + Math.max(0, list.contentHeight - list.height)
        list.contentY = Math.max(list.originY, Math.min(list.contentY + travel, last))
    }

    function cellsAt(x: real, y: real): var {
        const at = list.indexAt(list.width / 2, y)
        if (at < 0) {
            const next = y < list.originY ? 0 : list.count
            const between = y >= list.originY && y < list.originY + list.contentHeight
            return between ? null : { first: Qt.point(0, next), last: Qt.point(0, next - 1) }
        }
        const row = list.itemAtIndex(at)
        const aboveRow = rowHeight > 0 && y - row.y < row.height - rowHeight
        return { first: Qt.point(0, at), last: Qt.point(0, aboveRow ? at - 1 : at) }
    }

    Elastic {
        anchors.fill: parent
        flickable: list
        ListView {
            id: list
            width: scrollList.width
            height: scrollList.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationEnabled: false
            cacheBuffer: Math.max(0, scrollList.height)
        }
    }

    ScrollIndicator {
        id: indicator
        flickable: list
    }
}
