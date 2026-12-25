pragma ComponentBehavior: Bound
import QtQuick

FieldRow {
    id: row

    property string saved
    signal changed(string text)

    function save(): void {
        const tidy = text.trim()
        if (tidy !== text)
            setText(tidy)
        if (tidy !== saved)
            changed(tidy)
    }
    function settle(ok: bool): void {
        failed = !ok
    }

    clickable: true
    onClicked: focusField()
    onAccepted: leaveField()
    onEdited: failed = false
    onKeyPressed: event => {
        if (event.key !== Qt.Key_Escape)
            return
        setText(saved)
        leaveField()
        event.accepted = true
    }
    onFocusedChanged: if (!focused) save()
    onSavedChanged: if (!focused) setText(saved)
    Component.onCompleted: setText(saved)

    ClickAway {
        from: row
        watching: row.focused
        onClicked: row.leaveField()
    }
}
