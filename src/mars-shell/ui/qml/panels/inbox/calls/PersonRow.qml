pragma ComponentBehavior: Bound
import QtQuick

ListRow {
    id: personRow
    required property var person
    readonly property var numbers: person.numbers ?? []
    signal picked()

    padX: Tokens.chatRowPad
    enabled: numbers.length > 0
    onClicked: picked()

    function numberLine(entry: var): string {
        return [entry.label ?? "", entry.number ?? ""].filter(part => part !== "").join(" ")
    }

    Avatar {
        id: face
        size: Math.round(Tokens.faceM * TextZoom.factor)
        name: personRow.person.name ?? ""
        picture: personRow.person.picture ?? ""
    }

    Column {
        anchors.verticalCenter: face.verticalCenter
        x: face.width + Tokens.chatAvatarGap
        width: tail.x - x - Tokens.chatTailGap
        Txt {
            width: parent.width
            role: "name"
            elide: Text.ElideRight
            text: personRow.person.name ?? ""
        }
        Txt {
            width: parent.width
            role: "sub"
            elide: Text.ElideRight
            text: personRow.numbers.map(entry => personRow.numberLine(entry)).join(" · ")
        }
    }

    Row {
        id: tail
        anchors.verticalCenter: face.verticalCenter
        anchors.right: parent.right
        spacing: Tokens.chatMarkGap
        RowMark {
            anchors.verticalCenter: parent.verticalCenter
            visible: !!personRow.person.starred
            text: Tokens.glyphStar
        }
        RowMark {
            anchors.verticalCenter: parent.verticalCenter
            text: Tokens.glyphVoiceCall
        }
    }
}
