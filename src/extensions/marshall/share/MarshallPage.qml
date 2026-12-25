pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Item {
    id: page

    required property var device

    readonly property bool pageGone: pages.current !== "main" && !has(pages.current)

    function has(name: string): bool {
        return !!marshallState.control(name) || (name === "eq" && !!marshallState.control("eq_slot"))
    }

    width: parent ? parent.width : implicitWidth
    implicitHeight: pages.implicitHeight

    onPageGoneChanged: if (pageGone) pages.home()

    Extension { id: ext }

    AccessoryState {
        id: marshallState
        device: page.device
        extension: ext
        topicName: "marshall"
        objectPrefix: "marshall"
        onReadyChanged: if (!ready) pages.home()
        onDeviceIdChanged: pages.startAt("main")
    }

    Pages {
        id: pages
        width: page.width

        Page {
            name: "main"
            MarshallMain {
                width: parent.width
                marshall: marshallState
                onOpened: name => pages.enter(name)
            }
        }

        Page {
            name: "tone"
            title: "Sound mode"
            AccessoryChoices {
                width: parent.width
                accessory: marshallState
                control: "tone"
                choice: marshallState.control("tone")
            }
        }

        Page {
            name: "eq"
            title: "Equalizer"
            MarshallEqualizer {
                width: parent.width
                marshall: marshallState
            }
        }

        Page {
            name: "placement"
            title: "Placement"
            AccessoryChoices {
                width: parent.width
                accessory: marshallState
                control: "placement"
                choice: marshallState.control("placement")
            }
        }

        Page {
            name: "battery_preservation"
            title: "Battery preservation"
            AccessoryChoices {
                width: parent.width
                accessory: marshallState
                control: "battery_preservation"
                choice: marshallState.control("battery_preservation")
            }
        }
    }
}
