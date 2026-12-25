pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: waiting

    required property var camera
    property color ink: Theme.fg
    readonly property var selected: (camera.cameras ?? []).find(entry => entry.key === camera.selected) ?? null
    readonly property bool off: !!camera.off
    signal turnOnAsked()

    spacing: Tokens.pad

    Txt {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        color: waiting.ink
        text: waiting.off ? "The camera is off"
            : waiting.selected?.engine === "failed" ? "The camera didn’t start. Trying again…"
            : Shell.inBrowser ? "The camera stays off in a browser tab. On Mars this is a live preview."
            : "Starting the camera…"
    }
    Button {
        objectName: "camera.on"
        anchors.horizontalCenter: parent.horizontalCenter
        visible: waiting.off
        kind: "primary"
        text: "Turn On"
        onClicked: waiting.turnOnAsked()
    }
}
