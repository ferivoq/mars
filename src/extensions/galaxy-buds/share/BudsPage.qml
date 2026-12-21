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
        id: budsState
        device: page.device
        extension: ext
        topicName: "buds"
        objectPrefix: "buds"
        onReadyChanged: if (!ready) pages.home()
        onDeviceIdChanged: pages.startAt("main")
    }

    Pages {
        id: pages
        width: page.width

        Page {
            name: "main"
            BudsMain {
                width: parent.width
                buds: budsState
                onOpened: name => pages.enter(name)
            }
        }

        Page {
            name: "eq"
            title: "Equalizer"
            AccessoryChoices {
                width: parent.width
                accessory: budsState
                control: "eq"
                choice: budsState.control("eq")
            }
        }

        Page {
            name: "touch_hold"
            title: "Touch and hold"
            BudsTouchHold {
                width: parent.width
                buds: budsState
            }
        }
    }
}
