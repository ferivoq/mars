pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: column

    required property FileBrowser browser
    required property string path
    property string next: ""
    readonly property bool current: path === browser.folder
    readonly property RowModel rows: listing.rows
    readonly property CellsView cells: scroller
    onPathChanged: scroller.toTop()
    signal picked(var row)
    signal menuAsked(var row, Item at, real x, real y)
    signal resized(real wanted, bool all)
    signal fitAsked()

    function reveal(index: int): void { scroller.reveal(index) }
    function itemAt(index: int): Item { return scroller.itemAt(index) }

    Topic { id: listing; name: column.browser.folderTopic(column.path) }

    DropTint {
        anchors.fill: parent
        visible: emptySpace.hot
    }
    FileCarry {
        id: emptySpace
        anchors.fill: parent
        browser: column.browser
        into: column.current || (column.browser.targetArchive !== null && column.path !== column.browser.target
                                 && Shell.pathWithin(column.path, column.browser.targetArchive.path)) ? "" : column.path
    }
    MouseArea {
        anchors.fill: parent
        enabled: !column.current
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onPressed: mouse => {
            if (mouse.button === Qt.RightButton) {
                column.menuAsked(null, column, mouse.x, mouse.y)
            } else {
                column.browser.armBox(column, Qt.point(mouse.x, mouse.y))
                column.browser.goTo(column.path)
            }
            column.browser.focusList()
        }
    }
    ScrollList {
        id: scroller
        x: Tokens.relatedGap
        width: column.width - 2 * Tokens.relatedGap - 1
        height: column.height
        model: listing.rows
        acceptedButtons: Qt.NoButton
        delegate: FileRow {
            id: entry
            required property var row
            width: scroller.width
            browser: column.browser
            file: row
            compact: true
            picks: true
            ancestor: !column.current
            chosenHere: column.current ? browser.isChosen(row.path) : row.path === column.next
            onPicked: column.picked(row)
            onMenuAsked: (x, y) => column.menuAsked(row, entry, x, y)
        }
    }
    FolderState {
        x: Tokens.relatedGap
        width: scroller.width
        visible: column.path === column.browser.target && listing.rows.count === 0 && due
        browser: column.browser
    }
    Hairline {
        x: column.width - 1
        vertical: true
        height: column.height
    }
    ColumnGrip {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        size: column.width
        onResized: (wanted, all) => column.resized(wanted, all)
        onFitAsked: column.fitAsked()
    }
}
