pragma ComponentBehavior: Bound
import QtQuick

RoundedBox {
    id: tray

    property ListModel chips
    property Item frame: parent
    property bool targeting: false
    property bool hovered: false
    property string heldId
    property string poppedId
    property string title: "More items"
    property string empty: "Everything is on the bar."
    property string hint

    signal grabbed(string id, point at, point origin)
    signal dragged(point at)
    signal dropped()
    signal activated(string id)
    signal popped()

    implicitHeight: head.height + wrap.height + Tokens.pad
    radius: Tokens.small
    color: hovered ? Theme.alpha(Theme.accent, Tokens.hover)
        : targeting ? Theme.alpha(Theme.fg, Tokens.hover) : Theme.alpha(Theme.fg, 0)
    border.width: Tokens.outlineWidth
    border.color: hovered ? Theme.accent : Theme.alpha(Theme.accent, 0)

    Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    Behavior on border.color { ColorAnimation { duration: Tokens.stateMs } }

    Hairline {
        width: tray.width
        opacity: tray.targeting ? 0 : 1
        Behavior on opacity { NumberAnimation { duration: Tokens.stateMs } }
    }

    Item {
        id: head
        width: tray.width
        height: Tokens.pad + titleLine.height + Tokens.controlGap
        Txt {
            id: titleLine
            x: Tokens.pad
            y: Tokens.pad
            role: "sub"
            text: tray.title
        }
        Txt {
            x: tray.width - width - Tokens.pad
            y: Tokens.pad
            width: Math.min(implicitWidth, tray.width - titleLine.width - 3 * Tokens.pad)
            elide: Text.ElideRight
            role: "sub"
            text: tray.hint
        }
    }

    Item {
        id: wrap
        x: Tokens.pad
        y: head.height
        width: tray.width - 2 * Tokens.pad
        height: Math.max(flow.height, emptyLine.visible ? emptyLine.height : 0)

        Flow {
            id: flow
            width: parent.width
            spacing: Tokens.controlGap

            Repeater {
                model: tray.chips
                BarTrayChip {
                    id: chip
                    required property string itemId
                    required property string name
                    required property var model
                    frame: tray.frame
                    text: name
                    glyph: chip.model.glyph
                    faded: tray.heldId === itemId
                    pops: tray.poppedId === itemId
                    onGrabbed: (at, origin) => tray.grabbed(itemId, at, origin)
                    onDragged: at => tray.dragged(at)
                    onDropped: tray.dropped()
                    onActivated: tray.activated(itemId)
                    onPopped: tray.popped()
                }
            }
        }
        Txt {
            id: emptyLine
            visible: tray.chips.count === 0
            role: "sub"
            text: tray.empty
        }
    }
}
