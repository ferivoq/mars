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
        id: boseState
        device: page.device
        extension: ext
        topicName: "bose"
        objectPrefix: "bose"
        onReadyChanged: if (!ready) pages.home()
        onDeviceIdChanged: pages.startAt("main")
    }

    Pages {
        id: pages
        width: page.width

        Page {
            name: "main"
            BoseMain {
                width: parent.width
                bose: boseState
                onOpened: name => pages.enter(name)
            }
        }

        Page {
            name: "self_voice"
            title: "Self voice"
            AccessoryChoices {
                width: parent.width
                accessory: boseState
                control: "self_voice"
                choice: boseState.control("self_voice")
            }
        }

        Page {
            name: "shortcut"
            title: boseState.control("shortcut")?.name ?? "Shortcut"
            AccessoryChoices {
                width: parent.width
                accessory: boseState
                control: "shortcut"
                choice: boseState.control("shortcut")
            }
        }

        Page {
            name: "language"
            title: "Voice prompt language"
            AccessoryChoices {
                width: parent.width
                accessory: boseState
                control: "language"
                choice: boseState.control("language")
            }
        }

        Page {
            name: "auto_off"
            title: "Auto-off"
            AccessoryChoices {
                width: parent.width
                accessory: boseState
                control: "auto_off"
                choice: boseState.control("auto_off")
            }
        }
    }
}
