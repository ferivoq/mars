pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: list

    required property AccessoryState earbuds
    required property string menuKey

    readonly property var menu: (earbuds.control("menus") ?? ({}))[menuKey] ?? null
    readonly property var parts: menu ? menu.parts : []

    Repeater {
        model: list.parts.length
        Column {
            id: part
            required property int index
            readonly property var held: list.parts[index] ?? null
            width: list.width
            Header {
                first: part.index === 0
                visible: text !== ""
                text: part.held?.name ?? ""
            }
            AccessoryChoices {
                width: parent.width
                accessory: list.earbuds
                control: part.held?.control ?? ""
                choice: part.held
            }
        }
    }
}
