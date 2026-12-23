import QtQuick
import Mars.Kit

Row {
    id: mark

    property var choice: null

    spacing: 3

    Repeater {
        model: mark.choice?.lights ?? []
        Rectangle {
            required property bool modelData
            width: 5
            height: 5
            radius: 2.5
            color: Kit.theme.alpha(Kit.theme.fg, modelData ? 1 : 0.24)
        }
    }
}
