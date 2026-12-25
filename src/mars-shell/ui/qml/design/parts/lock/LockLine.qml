pragma ComponentBehavior: Bound
import QtQuick

Row {
    id: line

    required property LockNotes notes
    required property real textSize
    required property real widest
    readonly property bool awake: notes.awakeBecause !== ""
    readonly property real markGap: 0.5
    readonly property int markSize: Math.round(textSize)
    readonly property real widestText: awake ? widest - markSize - spacing : widest

    spacing: textSize * markGap

    CoffeeCup {
        visible: line.awake && line.notes.awakeIcon === ""
        anchors.verticalCenter: parent.verticalCenter
        size: line.markSize
        color: "white"
    }
    ThemeIcon {
        visible: line.awake && line.notes.awakeIcon !== ""
        anchors.verticalCenter: parent.verticalCenter
        name: line.notes.awakeIcon
        size: line.markSize
    }
    Row {
        Txt {
            width: Math.min(implicitWidth, line.widestText - whole.implicitWidth)
            elide: Text.ElideRight
            text: line.notes.awakeBecause
            color: "white"
            size: line.textSize
        }
        Txt {
            id: whole
            text: line.notes.keptWhole
            color: "white"
            size: line.textSize
        }
    }
}
