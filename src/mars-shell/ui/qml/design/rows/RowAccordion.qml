pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: accordion

    required property ScrollBox box
    property string opened
    property SettingsRow openedRow: null
    property SettingsRow closedRow: null

    function toggle(row: SettingsRow, key: string): void {
        closedRow = openedRow === row ? null : openedRow
        opened = opened === key ? "" : key
        openedRow = opened === "" ? null : row
        Qt.callLater(showOpened)
    }
    function showOpened(): void {
        const row = openedRow
        const before = closedRow
        if (!row)
            return
        const top = row.mapToItem(accordion.box.flick.contentItem, 0, 0).y
        const above = before && before.mapToItem(accordion.box.flick.contentItem, 0, 0).y < top
        const closing = above ? before.implicitHeight - before.sep - before.bodyHeight - before.belowHeight : 0
        const height = row.sep + row.bodyHeight + (row.detailItem ? row.detailItem.implicitHeight : 0)
        const bottom = top - closing + height
        if (bottom > accordion.box.contentHeight)
            accordion.box.reveal(row, true)
        else
            accordion.box.intoView(top - closing, bottom, true)
    }
}
