pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: cell

    required property string name
    required property Menu menu
    required property var optionsFor
    required property var act
    property alias inEffect: pick.inEffect
    readonly property var options: optionsFor(pick.shown)
    readonly property string shownName: options.find(option => option[1] === pick.shown)?.[0] ?? ""

    function openOptions(): void {
        menu.popup(cell, ground.x + ground.width / 2, ground.y + ground.height, menu.picks(options, pick.shown, picked => pick.choose(picked, cell.act)), "")
    }

    width: Tokens.pickColumn
    height: Tokens.roomyRow
    activeFocusOnTab: true
    Keys.onPressed: event => {
        if (ListKeys.activates(event)) {
            event.accepted = true
            cell.openOptions()
        }
    }
    Accessible.role: Accessible.ComboBox
    Accessible.name: `${name}: ${shownName}`
    Accessible.onPressAction: openOptions()

    HeldPick { id: pick }

    RoundedBox {
        id: ground
        anchors.verticalCenter: parent.verticalCenter
        x: words.x - Tokens.controlGap
        width: words.width + 2 * Tokens.controlGap
        height: Tokens.buttonHeight
        radius: Tokens.controlCorner(height)
        color: Theme.alpha(Theme.fg, hover.hovered ? Tokens.hover : 0)
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    FocusRing {
        visible: cell.activeFocus
        around: ground
        cornerRadius: ground.radius
    }
    Row {
        id: words
        x: cell.width - width
        height: cell.height
        spacing: Tokens.chevronGap
        Txt {
            height: parent.height
            text: cell.shownName
            color: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
        }
        Glyph {
            height: parent.height
            width: Tokens.chevronWidth
            text: Tokens.glyphChoices
            color: Theme.alpha(Theme.fg, Tokens.tertiaryAlpha)
            font.pixelSize: Tokens.secondary
        }
    }
    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    TapHandler {
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: cell.openOptions()
    }
}
