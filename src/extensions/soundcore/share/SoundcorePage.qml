pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Item {
    id: page

    required property var device

    readonly property var scene: soundcoreState.control("anc_scene")
    readonly property bool hasScene: !!scene

    width: parent ? parent.width : implicitWidth
    implicitHeight: pages.implicitHeight

    onHasSceneChanged: if (!hasScene) pages.home()

    Extension { id: ext }

    AccessoryState {
        id: soundcoreState
        device: page.device
        extension: ext
        topicName: "soundcore"
        objectPrefix: "soundcore"
        onReadyChanged: if (!ready) pages.home()
        onDeviceIdChanged: pages.startAt("main")
    }

    Pages {
        id: pages
        width: page.width

        Page {
            name: "main"
            SoundcoreMain {
                width: parent.width
                soundcore: soundcoreState
                onOpened: name => pages.enter(name)
            }
        }

        Page {
            name: "eq"
            title: "Equalizer"
            AccessoryChoices {
                width: parent.width
                accessory: soundcoreState
                control: "eq"
                choice: soundcoreState.control("eq")
            }
        }

        Page {
            name: "anc_scene"
            title: "Noise cancellation mode"
            AccessoryChoices {
                width: parent.width
                accessory: soundcoreState
                control: "anc_scene"
                choice: page.scene
            }
        }
    }
}
