pragma ComponentBehavior: Bound
import QtQuick

Nudge {
    id: tile

    required property string glyph
    required property string title
    required property string sourceName
    property bool picked: false
    property bool playable: true
    property bool busy: false
    signal played()
    signal changeAsked()

    readonly property real pad: Tokens.settingsCardPad
    readonly property real dotSide: 6
    readonly property real popFrom: 0.85

    function play(): void {
        if (!playable)
            return
        badge.pop(popFrom)
        played()
    }

    pressed: playable && tap.pressed
    implicitHeight: pad + Tokens.soundTileBadge + Tokens.fieldGap + words.implicitHeight + pad
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: `${tile.title}: ${tile.sourceName}`
    Accessible.onPressAction: tile.play()
    Keys.onPressed: event => {
        if (ListKeys.activates(event)) {
            event.accepted = true
            tile.play()
        }
    }

    RoundedBox {
        id: ground
        width: tile.width
        height: tile.height
        radius: Tokens.control
        opacity: tile.playable ? 1 : Tokens.disabledAlpha
        color: Theme.alpha(Theme.fg, Tokens.fill + (hover.hovered && tile.playable ? Tokens.hover : 0))
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }

        Nudge {
            id: badge
            x: tile.pad
            y: tile.pad
            width: Tokens.soundTileBadge
            height: Tokens.soundTileBadge
            RoundedBox {
                anchors.fill: parent
                radius: Tokens.control
                color: Theme.alpha(Theme.accent, Tokens.selected)
                Glyph {
                    anchors.fill: parent
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    visible: !waiting.shown
                    text: tile.glyph
                    font.pixelSize: Tokens.glyph
                    color: Theme.accent
                }
                Spinner {
                    anchors.centerIn: parent
                    visible: waiting.shown
                    spinning: waiting.shown
                }
            }
        }

        Column {
            id: words
            x: tile.pad
            y: badge.y + badge.height + Tokens.fieldGap
            width: tile.width - 2 * tile.pad
            Txt {
                width: parent.width
                role: "strong"
                elide: Text.ElideRight
                text: tile.title
            }
            Row {
                width: parent.width
                spacing: Tokens.controlGap
                RoundedBox {
                    visible: tile.picked
                    anchors.verticalCenter: parent.verticalCenter
                    width: tile.dotSide
                    height: tile.dotSide
                    radius: width / 2
                    color: Theme.accent
                }
                Txt {
                    width: parent.width - (tile.picked ? tile.dotSide + parent.spacing : 0)
                    role: "sub"
                    elide: Text.ElideRight
                    text: tile.sourceName
                }
            }
        }

        TipHover {
            id: hover
            parent: tile.hits
            cursorShape: tile.playable ? Qt.PointingHandCursor : Qt.ArrowCursor
        }
        TapHandler { id: tap; parent: tile.hits; gesturePolicy: TapHandler.ReleaseWithinBounds; onTapped: tile.play() }
    }

    Button {
        x: tile.width - width - tile.pad / 2
        y: tile.pad / 2
        text: "Change"
        ink: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
        activeFocusOnTab: true
        onClicked: tile.changeAsked()
    }

    FocusRing {
        visible: tile.activeFocus
        around: ground
        cornerRadius: ground.radius
    }

    Pending { id: waiting; active: tile.busy }
}
