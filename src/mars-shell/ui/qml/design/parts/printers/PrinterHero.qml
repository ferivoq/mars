pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: hero

    required property var printer
    required property string words
    signal opened()

    readonly property int room: 18

    width: parent ? parent.width : implicitWidth
    implicitHeight: column.implicitHeight + 2 * room
    objectName: "printers.hero"
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: printer.name ?? ""
    Accessible.onPressAction: hero.opened()
    Keys.onPressed: event => {
        if (ListKeys.activates(event)) {
            event.accepted = true
            hero.opened()
        }
    }

    RoundedBox {
        id: ground
        anchors.fill: parent
        radius: Tokens.card
        color: Theme.alpha(Theme.fg, hover.hovered ? Tokens.hover : Tokens.fill)
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    FocusRing {
        around: ground
        cornerRadius: Tokens.card
        visible: hero.activeFocus
    }
    HoverHandler { id: hover }
    TapHandler {
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: hero.opened()
    }
    Column {
        id: column
        y: hero.room
        width: parent.width
        spacing: Tokens.gap
        PrinterPicture {
            anchors.horizontalCenter: parent.horizontalCenter
            large: true
            look: hero.printer.look ?? "printer"
            picture: hero.printer.picture ?? ""
        }
        Txt {
            width: parent.width - 2 * Tokens.pad
            anchors.horizontalCenter: parent.horizontalCenter
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            role: "headline"
            text: (hero.printer.name ?? "") + "  ›"
        }
        Txt {
            width: parent.width - 2 * Tokens.pad
            anchors.horizontalCenter: parent.horizontalCenter
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            role: "sub"
            color: hero.printer.attention ? Theme.yellow : Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
            text: hero.words
        }
    }
}
