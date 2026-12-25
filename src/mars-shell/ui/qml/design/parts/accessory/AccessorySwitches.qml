pragma ComponentBehavior: Bound
import QtQuick

Repeater {
    id: list

    required property AccessoryState accessory
    required property var rows

    model: rows

    Grow {
        id: room

        required property var modelData
        readonly property string control: modelData.control
        readonly property var held: list.accessory.switches[control]

        width: parent ? parent.width : implicitWidth
        open: held !== undefined

        SettingsRow {
            groupItem: room
            title: room.modelData.title
            sub: list.accessory.trouble(room.control)
            subTone: "danger"
            below: Component {
                RowNote { text: room.modelData.note }
            }
            trail: Component {
                Switch {
                    objectName: list.accessory.objectPrefix + "." + room.control
                    checked: room.held === true
                    act: (on, done) => list.accessory.change(room.control, on, done)
                }
            }
        }
    }
}
