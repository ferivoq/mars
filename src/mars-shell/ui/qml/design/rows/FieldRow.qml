pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    property alias text: entry.text
    property alias placeholder: entry.placeholder
    property alias maxLength: entry.maxLength
    property alias failed: entry.error
    readonly property alias focused: entry.focused
    signal accepted()
    signal edited()
    signal keyPressed(var event)

    function setText(text: string): void { entry.setText(text) }
    function focusField(): void { entry.focusField() }
    function leaveField(): void { entry.focus = false }

    editing: true
    editAligned: true

    Field {
        id: entry
        parent: row.editSlot
        objectName: row.objectName + ".field"
        kind: "inline"
        textAlign: 1
        accessibleName: row.title
        width: row.editSlot.width
        anchors.verticalCenter: row.editSlot.verticalCenter
        onAccepted: row.accepted()
        onEdited: row.edited()
        onKeyPressed: event => row.keyPressed(event)
    }
}
