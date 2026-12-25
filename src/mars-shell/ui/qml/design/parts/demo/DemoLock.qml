pragma ComponentBehavior: Bound
import QtQuick

Rectangle {
    id: cover

    property bool shown: false
    readonly property real clockShare: 0.24

    color: Theme.bg
    opacity: Tokens.unit(arrival.value)

    Spring { id: arrival; feel: Feels.glide; target: cover.shown ? 1 : 0 }
    Txt {
        anchors.centerIn: parent
        size: cover.height * cover.clockShare
        num: true
        font.weight: Font.Black
        color: Theme.fgBright
        text: Clock.format(Format.clockPattern, Clock.minute)
    }
}
