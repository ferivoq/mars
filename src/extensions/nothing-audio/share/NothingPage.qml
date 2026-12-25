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
        id: earphonesState
        device: page.device
        extension: ext
        topicName: "earphones"
        objectPrefix: "earphones"
        noun: "earphones"
        onReadyChanged: if (!ready) pages.home()
        onDeviceIdChanged: pages.startAt("main")
    }

    Pages {
        id: pages
        width: page.width

        Page {
            name: "main"
            NothingMain {
                width: parent.width
                earphones: earphonesState
                onOpened: name => pages.enter(name)
            }
        }

        Page {
            name: "anc_strength"
            title: "Noise cancellation strength"
            AccessoryChoices {
                width: parent.width
                accessory: earphonesState
                control: "anc_strength"
                choice: earphonesState.control("anc_strength")
            }
        }

        Page {
            name: "eq"
            title: "Equalizer"
            AccessoryChoices {
                width: parent.width
                accessory: earphonesState
                control: "eq"
                choice: earphonesState.control("eq")
            }
        }
    }
}
