pragma ComponentBehavior: Bound
import QtQuick

Appear {
    id: note

    required property SharePicker picker
    readonly property string who: picker.appName !== "" ? picker.appName : "An app"
    readonly property bool picked: picker.chosen !== null
    readonly property int iconSize: 20
    readonly property int around: 6
    readonly property int lead: 8

    origin: Qt.point(0.5, 0)
    lift: -16

    Glass {
        pill: true
        inset: note.around
        MouseArea {
            width: row.width
            height: row.height
            acceptedButtons: Qt.AllButtons
        }
        Row {
            id: row
            spacing: Tokens.gap
            leftPadding: note.lead

            AppIcon {
                anchors.verticalCenter: parent.verticalCenter
                visible: !note.picked && (note.picker.requester?.icon ?? "") !== ""
                name: note.picker.requester?.icon ?? ""
                size: note.iconSize
            }
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                role: "strong"
                text: note.picked ? `Share ${note.picker.labelOf(note.picker.chosen)} with ${note.who}?` : `${note.who} wants to share.`
            }
            Txt {
                anchors.verticalCenter: parent.verticalCenter
                visible: !note.picked
                role: "sub"
                text: "Click a window, drag over any part, or"
            }
            Button {
                anchors.verticalCenter: parent.verticalCenter
                visible: !note.picker.screenChosen
                glyph: Tokens.glyphShareScreen
                text: "Whole screen"
                onClicked: note.picker.chooseScreen()
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                visible: note.picked
                spacing: Tokens.relatedGap
                Switch {
                    anchors.verticalCenter: parent.verticalCenter
                    checked: note.picker.remember
                    onToggled: on => {
                        note.picker.rememberTouched = true
                        note.picker.remember = on
                    }
                }
                Txt {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Share again without asking"
                }
            }
            Button {
                anchors.verticalCenter: parent.verticalCenter
                objectName: "share.cancel"
                text: "Cancel"
                onClicked: note.picker.cancel()
            }
            Button {
                anchors.verticalCenter: parent.verticalCenter
                objectName: "share.share"
                visible: note.picked
                kind: "primary"
                text: "Share"
                onClicked: note.picker.share()
            }
        }
    }
}
