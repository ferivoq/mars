pragma ComponentBehavior: Bound
import QtQuick

RoundedLayer {
    id: preview

    required property var wallpaper
    required property LockNotes notes
    property bool music: false
    readonly property real dateAlpha: 0.72
    readonly property real lineAlpha: 0.62
    readonly property real widest: width - 2 * Tokens.pad

    height: Tokens.lockPreviewHeight

    LockBackdrop {
        id: backdrop
        anchors.fill: parent
        wallpaper: preview.wallpaper
    }
    Column {
        anchors.centerIn: parent
        Txt {
            anchors.horizontalCenter: parent.horizontalCenter
            role: "sub"
            color: Theme.alpha("white", preview.dateAlpha)
            text: Clock.format(Format.clockWeekdayPattern, Clock.minute)
        }
        GlassClock {
            id: clock
            anchors.horizontalCenter: parent.horizontalCenter
            size: Tokens.lockPreviewClock
            wall: backdrop.texture
            morphs: false
            wallRect: Qt.rect((parent.x + x) / preview.width, (parent.y + y) / preview.height, width / preview.width, height / preview.height)
        }
        LockLine {
            anchors.horizontalCenter: parent.horizontalCenter
            opacity: preview.notes.hasLine ? preview.lineAlpha : 0
            notes: preview.notes
            textSize: Tokens.secondary
            widest: preview.widest
        }
    }
    Txt {
        y: Tokens.pad
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(implicitWidth, preview.widest)
        elide: Text.ElideRight
        role: "sub"
        color: Theme.alpha("white", preview.dateAlpha)
        text: preview.notes.ownText
    }
    Row {
        visible: preview.music
        anchors.horizontalCenter: parent.horizontalCenter
        y: preview.height - height - Tokens.pad
        spacing: Tokens.controlGap
        opacity: preview.lineAlpha
        Glyph {
            anchors.verticalCenter: parent.verticalCenter
            text: Tokens.glyphPause
            color: "white"
            font.pixelSize: Tokens.secondary
        }
        Txt {
            anchors.verticalCenter: parent.verticalCenter
            role: "sub"
            color: "white"
            text: "Now playing"
        }
    }
}
