pragma ComponentBehavior: Bound
import QtQuick

ListRow {
    id: callRow
    required property var call
    readonly property bool missed: call.kind === "missed"
    readonly property bool callable: (call.number ?? "") !== ""
    readonly property int count: Number(call.count ?? 1) || 1
    signal picked()

    padX: Tokens.chatRowPad
    enabled: callable
    onClicked: picked()

    Avatar {
        id: face
        size: Math.round(Tokens.faceM * TextZoom.factor)
        name: callRow.call.name ?? ""
        picture: callRow.call.picture ?? ""
    }

    Column {
        anchors.verticalCenter: face.verticalCenter
        x: face.width + Tokens.chatAvatarGap
        width: tail.x - x - Tokens.chatTailGap
        Row {
            width: parent.width
            spacing: Tokens.chatMarkGap
            Txt {
                id: name
                width: Math.min(implicitWidth, parent.width - (times.visible ? times.width + parent.spacing : 0))
                role: "name"
                color: callRow.missed ? Theme.red : Theme.fg
                elide: Text.ElideRight
                text: callRow.call.name ?? ""
            }
            Txt {
                id: times
                anchors.verticalCenter: name.verticalCenter
                visible: callRow.count > 1
                role: "sub"
                num: true
                color: callRow.missed ? Theme.red : Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
                text: `(${callRow.count})`
            }
        }
        Row {
            width: parent.width
            spacing: Tokens.chatMarkGap
            RowMark {
                id: kindMark
                anchors.verticalCenter: parent.verticalCenter
                leftPadding: 0
                color: callRow.missed ? Theme.red : Theme.alpha(Theme.fg, Tokens.tertiaryAlpha)
                text: Tokens.callKindGlyph(callRow.call.kind ?? "")
            }
            Txt {
                width: parent.width - kindMark.width - parent.spacing
                role: "sub"
                elide: Text.ElideRight
                text: [Tokens.callKindWord(callRow.call.kind ?? ""), callRow.call.sim ?? ""].filter(part => part !== "").join(" · ")
            }
        }
    }

    Column {
        id: tail
        anchors.verticalCenter: face.verticalCenter
        anchors.right: parent.right
        spacing: Tokens.callTailGap
        Txt {
            anchors.right: parent.right
            role: "caption"
            num: true
            text: callRow.call.when ?? ""
        }
        RowMark {
            anchors.right: parent.right
            visible: callRow.callable
            text: Tokens.glyphVoiceCall
        }
    }
}
