pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: hero

    required property string name
    required property string words
    required property url picture
    property alias trail: trailBox.data
    readonly property int coverWidth: 52
    readonly property int room: 14

    width: parent ? parent.width : implicitWidth
    implicitHeight: cover.implicitHeight + 2 * room

    GameCover {
        id: cover
        x: Tokens.pad
        y: hero.room
        wide: hero.coverWidth
        picture: hero.picture
    }
    Column {
        x: cover.x + cover.width + Tokens.pad
        width: trailBox.x - x - Tokens.gap
        anchors.verticalCenter: parent.verticalCenter
        Txt {
            id: title
            width: parent.width
            role: "title"
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            text: hero.name
            TipHover { text: title.truncated ? hero.name : "" }
        }
        Txt {
            width: parent.width
            role: "sub"
            elide: Text.ElideRight
            text: hero.words
        }
    }
    Row {
        id: trailBox
        anchors.right: parent.right
        anchors.rightMargin: Tokens.rowInset
        anchors.verticalCenter: parent.verticalCenter
        spacing: Tokens.controlGap
    }
}
