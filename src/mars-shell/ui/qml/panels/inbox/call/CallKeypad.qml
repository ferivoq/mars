pragma ComponentBehavior: Bound
import QtQuick

FocusScope {
    id: keypad

    required property CallCard card
    property string sent: ""
    readonly property var keys: [["1", ""], ["2", "ABC"], ["3", "DEF"], ["4", "GHI"], ["5", "JKL"], ["6", "MNO"],
                                 ["7", "PQRS"], ["8", "TUV"], ["9", "WXYZ"], ["*", ""], ["0", "+"], ["#", ""]]
    readonly property int columns: Tokens.callKeyColumns
    readonly property int gap: Tokens.relatedGap
    readonly property real cellWidth: (width - (columns - 1) * gap) / columns
    signal closeAsked()

    implicitHeight: column.implicitHeight

    function begin(): void {
        sent = ""
        forceActiveFocus()
    }
    function press(tone: string): void {
        sent = (sent + tone).slice(-Tokens.callTonesShown)
        card.act("inbox.call_tones", { tones: tone }, false)
    }

    Keys.onPressed: event => {
        if (event.key === Qt.Key_Escape) {
            keypad.closeAsked()
            event.accepted = true
        } else if (event.text !== "" && "0123456789*#".indexOf(event.text) >= 0) {
            keypad.press(event.text)
            event.accepted = true
        }
    }

    Column {
        id: column
        width: keypad.width
        spacing: keypad.gap

        Txt {
            objectName: "inbox.call.tones"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideLeft
            num: true
            size: Tokens.padKeyText
            text: keypad.sent !== "" ? keypad.sent : " "
        }
        Item {
            width: parent.width
            height: Math.ceil(keypad.keys.length / keypad.columns) * (Tokens.padKeyLeast + keypad.gap) - keypad.gap
            Repeater {
                model: keypad.keys
                PadKey {
                    required property var modelData
                    required property int index
                    objectName: `inbox.call.tone.${modelData[0]}`
                    x: (index % keypad.columns) * (keypad.cellWidth + keypad.gap)
                    y: Math.floor(index / keypad.columns) * (Tokens.padKeyLeast + keypad.gap)
                    width: keypad.cellWidth
                    height: Tokens.padKeyLeast
                    kind: "digit"
                    text: modelData[0]
                    second: modelData[1]
                    secondLine: true
                    onActivated: keypad.press(modelData[0])
                    onHeld: keypad.press(modelData[0])
                }
            }
        }
    }
}
