pragma ComponentBehavior: Bound
import QtQuick

FocusScope {
    id: found

    property alias placeholder: search.placeholder
    property string emptyText: "No matches"
    property string credit
    property var rows: null
    property string rowsFor
    property bool pickWaits: false
    property string chosen
    property string failure
    property var subOf: row => row.sub ?? ""
    property var captionOf: row => ""
    property int cursor: -1
    readonly property string query: search.text
    readonly property bool answersQuery: rows !== null && rowsFor === query
    signal picked(var row, bool byKey)
    signal dismissed()

    implicitHeight: column.height + 2 * Tokens.controlGap
    width: parent ? parent.width : implicitWidth

    function step(by: int): void {
        const last = (rows ?? []).length - 1
        if (last < 0)
            return
        cursor = Math.max(0, Math.min(last, cursor + by))
        list.reveal(cursor)
    }
    function pickAtCursor(): void {
        pickWaits = cursor < 0 && !answersQuery
        if (pickWaits)
            return
        const row = (rows ?? [])[cursor < 0 && query !== "" ? 0 : cursor]
        if (row)
            picked(row, true)
    }
    function startOver(): void {
        search.text = ""
        cursor = -1
        list.toTop()
        search.focusField()
    }
    onQueryChanged: {
        cursor = -1
        pickWaits = false
    }
    onAnswersQueryChanged: if (answersQuery && pickWaits) pickAtCursor()
    onRowsChanged: if (cursor < 0) list.toTop()
    Component.onCompleted: search.focusField()

    Column {
        id: column
        x: Tokens.textIndent
        y: Tokens.controlGap
        width: parent.width - Tokens.textIndent - Tokens.rowInset
        spacing: Tokens.controlGap

        Field {
            id: search
            objectName: "found.search"
            width: parent.width
            focus: true
            kind: "search"
            onAccepted: found.pickAtCursor()
            onKeyPressed: event => {
                if (event.key === Qt.Key_Escape)
                    found.dismissed()
                else if (event.key === Qt.Key_Down || event.key === Qt.Key_Up)
                    found.step(event.key === Qt.Key_Down ? 1 : -1)
                else
                    return
                event.accepted = true
            }
        }
        Item {
            width: parent.width
            height: Tokens.inRowPickListHeight
            ScrollList {
                id: list
                anchors.fill: parent
                model: found.rows ?? []
                delegate: PickRow {
                    id: pick
                    required property var modelData
                    required property int index
                    width: list.width - list.indicatorRoom
                    leadless: true
                    selected: pick.modelData.id === found.chosen
                    held: pick.index === found.cursor
                    title: pick.modelData.title
                    sub: found.subOf(pick.modelData)
                    caption: found.captionOf(pick.modelData)
                    onClicked: found.picked(pick.modelData, false)
                }
            }
            Txt {
                anchors.centerIn: parent
                width: parent.width
                visible: found.failure !== "" || found.rows?.length === 0
                role: "empty"
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: found.failure !== "" ? found.failure : found.emptyText
            }
        }
        Txt {
            width: parent.width
            visible: found.credit !== ""
            role: "caption"
            elide: Text.ElideRight
            text: found.credit
        }
    }
}
