pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Item {
    id: page

    required property var device

    width: parent ? parent.width : implicitWidth
    implicitHeight: pages.implicitHeight

    Extension { id: ext }

    AccessoryState {
        id: sonyState
        device: page.device
        extension: ext
        topicName: "headphones"
        objectPrefix: "sony"
        noun: "headphones"
        onReadyChanged: if (!ready) pages.home()
        onDeviceIdChanged: pages.startAt("main")
    }

    Pages {
        id: pages
        width: page.width

        Page {
            name: "main"
            SonyMain {
                width: parent.width
                sony: sonyState
                onOpened: name => pages.enter(name)
            }
        }

        Page {
            name: "eq"
            title: "Equalizer"
            SonyEqualizer {
                width: parent.width
                sony: sonyState
            }
        }

        Page {
            name: "speak_to_chat"
            title: "Speak-to-Chat"
            SonySpeakToChat {
                width: parent.width
                sony: sonyState
            }
        }

        Page {
            name: "auto_power_off"
            title: "Turn off automatically"
            AccessoryChoices {
                width: parent.width
                accessory: sonyState
                control: "auto_power_off"
                choice: sonyState.control("auto_power_off")
            }
        }
    }
}
