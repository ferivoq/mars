pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: bar

    required property Flickable flickable
    property string accessibleName
    readonly property real thumbLeast: 56
    readonly property real line: 8
    readonly property real hitHeight: 24
    readonly property real restAlpha: 0.35
    readonly property real heldAlpha: 0.6
    readonly property real most: Math.max(0, flickable.contentWidth - flickable.width)
    readonly property real thumbWidth: Math.max(thumbLeast, width * flickable.width / Math.max(1, flickable.contentWidth))
    readonly property real travel: Math.max(1, width - thumbWidth)
    readonly property real thumbX: most > 0 ? Math.max(0, Math.min(1, flickable.contentX / most)) * travel : 0
    signal scrolled(real contentX)
    signal pageAsked(int direction)
    signal released()

    visible: most > 0
    implicitHeight: hitHeight
    Accessible.role: Accessible.ScrollBar
    Accessible.name: bar.accessibleName

    RoundedBox {
        y: (bar.height - height) / 2
        width: bar.width
        height: bar.line
        radius: height / 2
        color: Theme.alpha(Theme.fg, Tokens.fill)
    }
    RoundedBox {
        x: bar.thumbX
        y: (bar.height - height) / 2
        width: bar.thumbWidth
        height: bar.line
        radius: height / 2
        color: Theme.alpha(Theme.fg, pointer.pressed || pointer.containsMouse ? bar.heldAlpha : bar.restAlpha)
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    MouseArea {
        id: pointer
        property real grabbedAt: 0
        property bool dragging: false
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        onPressed: event => {
            const onThumb = event.x >= bar.thumbX && event.x <= bar.thumbX + bar.thumbWidth
            dragging = onThumb
            if (onThumb)
                grabbedAt = event.x - bar.thumbX
            else
                bar.pageAsked(event.x < bar.thumbX ? -1 : 1)
        }
        onPositionChanged: event => {
            if (dragging)
                bar.scrolled(Math.max(0, Math.min(1, (event.x - grabbedAt) / bar.travel)) * bar.most)
        }
        onReleased: {
            if (dragging)
                bar.released()
            dragging = false
        }
        onCanceled: dragging = false
    }
}
