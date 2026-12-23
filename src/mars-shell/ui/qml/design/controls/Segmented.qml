pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: segmented

    property var choices: []
    property var chosen: null
    property var act: null
    property bool onStage: false
    property Component face: null
    signal picked(var key)

    readonly property real inset: 2
    readonly property real padX: 11
    readonly property real padY: 5
    readonly property real stageTrackAlpha: 0.12
    readonly property real stageThumbAlpha: 0.24
    readonly property real stageQuietAlpha: 0.6
    readonly property var shown: hold.shown
    readonly property int chosenIndex: choices.findIndex(choice => choice.key === shown)
    readonly property Item chosenItem: chosenIndex >= 0 && buttons.count > chosenIndex ? buttons.itemAt(chosenIndex) : null
    readonly property real chosenLeft: chosenItem ? row.x + chosenItem.x : 0
    readonly property real chosenRight: chosenItem ? row.x + chosenItem.x + chosenItem.width : 0
    readonly property bool mapped: visible && Window.window !== null && Window.window.visible

    opacity: enabled ? 1 : Tokens.disabledAlpha
    implicitWidth: row.implicitWidth + 2 * inset
    implicitHeight: row.implicitHeight + 2 * inset

    function place(): void {
        if (!chosenItem)
            return
        if (!mapped || !edges.placed)
            edges.jumpTo(chosenLeft, chosenRight)
        else
            edges.slideTo(chosenLeft, chosenRight)
    }
    onChosenLeftChanged: place()
    onChosenRightChanged: place()

    function pick(key: var): void {
        picked(key)
        if (act)
            hold.choose(key, act)
    }

    HeldPick { id: hold; inEffect: segmented.chosen }
    PillEdges { id: edges }

    function reveal(): void {
        if (!chosenItem || !strip.interactive)
            return
        const left = chosenLeft - inset
        const right = chosenRight + inset
        if (left < strip.contentX)
            strip.contentX = left
        else if (right > strip.contentX + strip.width)
            strip.contentX = right - strip.width
    }
    onChosenItemChanged: reveal()

    Flickable {
        id: strip
        width: segmented.width
        height: segmented.height
        contentWidth: segmented.implicitWidth
        contentHeight: height
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentWidth > width
        clip: interactive

        RoundedBox {
            id: track
            width: strip.contentWidth
            height: strip.height
            radius: Tokens.controlCorner(height)
            color: segmented.onStage ? Qt.rgba(1, 1, 1, segmented.stageTrackAlpha) : Theme.alpha(Theme.fg, Tokens.fill)
        }
        RoundedBox {
            id: thumb
            visible: segmented.chosenItem !== null
            x: edges.left
            y: segmented.inset
            width: edges.right - edges.left
            height: row.height
            radius: Math.max(Tokens.smallCorner(height), track.radius - segmented.inset)
            color: segmented.onStage ? Qt.rgba(1, 1, 1, segmented.stageThumbAlpha) : Theme.surface
            Shadow {
                card: thumb
                radius: thumb.radius
                layers: [[1, 2, 0.25], [0, 0, 0]]
                room: [3, 2, 4]
            }
        }

        Row {
            id: row
            x: segmented.inset
            y: segmented.inset
            spacing: segmented.inset
            Repeater {
                id: buttons
                model: segmented.choices
                Item {
                    id: button
                    required property var modelData
                    readonly property bool on: modelData.key === segmented.shown
                    objectName: "segment." + modelData.key
                    width: (drawing.active ? drawing.implicitWidth : label.implicitWidth) + 2 * segmented.padX
                    height: label.implicitHeight + 2 * segmented.padY
                    Txt {
                        id: label
                        anchors.centerIn: parent
                        visible: !drawing.active
                        text: button.modelData.name
                        font.weight: Font.Medium
                        color: segmented.onStage ? Qt.rgba(1, 1, 1, button.on || hover.hovered ? 1 : segmented.stageQuietAlpha)
                             : button.on || hover.hovered ? Theme.fgBright : Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
                        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
                    }
                    Loader {
                        id: drawing
                        anchors.centerIn: parent
                        active: segmented.face !== null && button.modelData.drawn === true
                        sourceComponent: segmented.face
                        onLoaded: item.choice = Qt.binding(() => button.modelData)
                    }
                    TipHover { text: drawing.active ? button.modelData.name : "" }
                    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        gesturePolicy: TapHandler.ReleaseWithinBounds
                        onTapped: if (!button.on) segmented.pick(button.modelData.key)
                    }
                }
            }
        }
    }
}
