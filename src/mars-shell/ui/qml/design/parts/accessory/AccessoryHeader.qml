pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: header

    required property AccessoryState accessory
    property bool introduced: false
    property real pictureSize: Tokens.devicePicture
    property real pictureRoom: pictureSize
    property Component over: null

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

    Item {
        width: parent.width
        height: header.pictureRoom
        visible: header.accessory.picture !== ""
        DevicePicture {
            id: picture
            anchors.centerIn: parent
            width: header.pictureSize
            height: header.pictureSize
            picture: header.accessory.picture
            intro: header.introduced ? "" : header.accessory.intro
            replays: true
        }
        Loader {
            anchors.fill: picture
            sourceComponent: header.over
            opacity: picture.atRest ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Tokens.stateMs } }
        }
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
