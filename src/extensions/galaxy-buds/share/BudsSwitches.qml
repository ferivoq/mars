pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Repeater {
    id: list

    required property BudsState buds
    required property var rows

    model: rows

    Grow {
        id: room

        required property var modelData
        readonly property string control: modelData.control
        readonly property var held: list.buds.switches[control]

        width: parent ? parent.width : implicitWidth
        open: held !== undefined

        SettingsRow {
            groupItem: room
            title: room.modelData.title
            sub: list.buds.trouble(room.control)
            subTone: "danger"
            below: Component {
                RowNote { text: room.modelData.note }
            }
            trail: Component {
                Switch {
                    objectName: "buds." + room.control
                    checked: room.held === true
                    act: (on, done) => list.buds.change(room.control, on, done)
                }
            }
        }
    }
}
