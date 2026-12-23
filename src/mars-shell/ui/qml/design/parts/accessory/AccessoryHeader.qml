pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: header

    required property AccessoryState accessory
    property bool introduced: false

    width: parent ? parent.width : implicitWidth
    visible: accessory.picture !== "" || battery.known || accessory.notice !== ""
    spacing: Tokens.groupGap

    OnScreen.onShownChanged: if (!OnScreen.shown && accessory.intro !== "") introduced = true
    Connections {
        target: header.accessory
        function onIntroChanged(): void {
            header.introduced = false
        }
    }

    DevicePicture {
        anchors.horizontalCenter: parent.horizontalCenter
        width: Tokens.devicePicture
        height: Tokens.devicePicture
        visible: header.accessory.picture !== ""
        picture: header.accessory.picture
        intro: header.introduced ? "" : header.accessory.intro
        replays: true
    }

    AccessoryBattery {
        id: battery
        anchors.horizontalCenter: parent.horizontalCenter
        levels: header.accessory.battery
        charging: header.accessory.charging
        objectPrefix: header.accessory.objectPrefix
    }

    EmptyState {
        visible: header.accessory.notice !== ""
        tone: header.accessory.unreachable ? "danger" : "empty"
        text: header.accessory.notice
        actions: [
            Button {
                objectName: header.accessory.objectPrefix + ".retry"
                visible: header.accessory.unreachable
                enabled: !header.accessory.retrying
                text: "Try Again"
                onClicked: header.accessory.retry()
            }
        ]
    }
}
