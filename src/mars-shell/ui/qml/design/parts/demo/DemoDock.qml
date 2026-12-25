pragma ComponentBehavior: Bound
import QtQuick

Appear {
    id: dock

    readonly property real dockWidth: 112
    readonly property real dockHeight: 26
    readonly property real iconSize: 14
    readonly property real iconGap: 8
    readonly property real corner: 9
    readonly property real iconCorner: 4
    readonly property int icons: 5
    readonly property int hotIcon: 1
    readonly property int coolIcon: 3

    origin: Qt.point(0.5, 1)

    SketchSurface {
        implicitWidth: dock.dockWidth
        implicitHeight: dock.dockHeight
        radius: dock.corner

        Row {
            anchors.centerIn: parent
            spacing: dock.iconGap
            Repeater {
                model: dock.icons
                SketchLine {
                    required property int index
                    length: dock.iconSize
                    thick: dock.iconSize
                    radius: dock.iconCorner
                    color: index === dock.hotIcon ? Theme.alpha(Theme.accent, Tokens.secondaryAlpha)
                         : index === dock.coolIcon ? Theme.alpha(Theme.purple, Tokens.secondaryAlpha)
                         : Theme.alpha(Theme.fg, Tokens.selected)
                }
            }
        }
    }
}
