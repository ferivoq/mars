pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: keyRow

    required property var combo
    property bool recording: false
    property bool changeable: false
    property bool removable: false
    property bool modifiersOnly: false
    property bool acting: false
    property string refusal
    property string hint

    signal changeAsked()
    signal removeAsked()
    signal recordCancelled()
    signal keysPressed(var modifiers, int keycode)

    title: combo.length === 0 && !recording ? "No keys" : ""
    sub: refusal !== "" ? refusal : recording ? hint : ""
    subError: refusal !== ""

    titleTrail: Component {
        Item {
            implicitWidth: keyRow.recording ? recorder.implicitWidth : caps.implicitWidth
            implicitHeight: keyRow.recording ? recorder.implicitHeight : caps.implicitHeight
            KeyCombos {
                id: caps
                visible: !keyRow.recording
                combos: keyRow.combo.length > 0 ? [keyRow.combo] : []
            }
            KeyRecorder {
                id: recorder
                recording: keyRow.recording
                modifiersOnly: keyRow.modifiersOnly
                onPressed: (modifiers, keycode) => keyRow.keysPressed(modifiers, keycode)
                onCancelled: keyRow.recordCancelled()
            }
        }
    }
    trail: Component {
        Row {
            spacing: Tokens.controlGap
            Button {
                visible: keyRow.recording
                anchors.verticalCenter: parent.verticalCenter
                text: "Cancel"
                onClicked: keyRow.recordCancelled()
            }
            Button {
                visible: keyRow.changeable && !keyRow.recording
                anchors.verticalCenter: parent.verticalCenter
                text: "Change"
                enabled: !keyRow.acting
                onClicked: keyRow.changeAsked()
            }
            Button {
                visible: keyRow.removable && !keyRow.recording
                anchors.verticalCenter: parent.verticalCenter
                kind: "icon"
                glyph: Tokens.glyphClose
                tip: "Remove these keys"
                enabled: !keyRow.acting
                onClicked: keyRow.removeAsked()
            }
        }
    }
}
