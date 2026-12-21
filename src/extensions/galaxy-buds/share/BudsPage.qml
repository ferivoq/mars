pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Item {
    id: page

    required property var device

    width: parent ? parent.width : implicitWidth
    implicitHeight: pages.implicitHeight

    BudsState {
        id: budsState
        device: page.device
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
            BudsChoices {
                width: parent.width
                buds: budsState
                control: "eq"
                options: budsState.equalizer ? budsState.equalizer.presets : []
                chosen: budsState.equalizer ? budsState.equalizer.preset : null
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
