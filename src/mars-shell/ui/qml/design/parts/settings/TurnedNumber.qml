pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: number

    property string text
    property string name
    property bool turnable: false
    property real pull: 0
    property bool pulledByFingers: false
    readonly property real stepRoom: turnable ? Tokens.turnedClockStepRoom : 0
    readonly property bool hovered: pointer.containsMouse
    signal turned(int steps)

    implicitWidth: turnable ? twoDigits.width + 2 * Tokens.gap : digits.implicitWidth
    implicitHeight: digits.implicitHeight + 2 * stepRoom
    activeFocusOnTab: turnable || activeFocus
    onTurnableChanged: if (!turnable) focus = false
    Accessible.role: turnable ? Accessible.SpinBox : Accessible.StaticText
    Accessible.name: number.name
    Accessible.description: number.text
    Accessible.onIncreaseAction: number.turned(1)
    Accessible.onDecreaseAction: number.turned(-1)

    function pullBy(travel: real, step: real): void {
        pull += travel
        const steps = Math.trunc(pull / step)
        if (steps === 0)
            return
        pull -= steps * step
        turned(steps)
    }
    function stepAt(y: real): int {
        return y < stepRoom ? 1 : y > height - stepRoom ? -1 : 0
    }

    Keys.onPressed: event => {
        if (!turnable || (event.key !== Qt.Key_Up && event.key !== Qt.Key_Down))
            return
        event.accepted = true
        number.turned(event.key === Qt.Key_Up ? 1 : -1)
    }

    TextMetrics {
        id: twoDigits
        font: digits.font
        text: "00"
    }
    RoundedBox {
        id: ground
        anchors.fill: parent
        visible: number.turnable
        radius: Tokens.controlCorner(height)
        color: Theme.alpha(Theme.fg, Tokens.fill + (number.hovered ? Tokens.hover : 0))
        Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
    }
    Txt {
        id: digits
        anchors.centerIn: parent
        size: Tokens.turnedClockText
        font.weight: Font.DemiBold
        num: true
        text: number.text
    }

    component Step: Glyph {
        required property int by
        anchors.horizontalCenter: parent.horizontalCenter
        height: number.stepRoom
        visible: number.turnable
        color: Theme.alpha(Theme.fg, number.hovered && number.stepAt(pointer.mouseY) === by ? 1 : Tokens.tertiaryAlpha)
    }
    Step { by: 1; text: Tokens.glyphUp }
    Step { by: -1; text: Tokens.glyphDown; y: number.height - height }

    MouseArea {
        id: pointer
        property real heldAt
        property bool dragged: false
        anchors.fill: parent
        enabled: number.turnable
        hoverEnabled: true
        preventStealing: true
        cursorShape: number.stepAt(mouseY) !== 0 ? Qt.PointingHandCursor : Qt.SizeVerCursor
        onPressed: mouse => {
            number.forceActiveFocus()
            number.pull = 0
            heldAt = mouse.y
            dragged = false
        }
        onPositionChanged: mouse => {
            if (!pressed)
                return
            dragged = dragged || Math.abs(heldAt - mouse.y) >= Tokens.turnedClockDragStep
            if (!dragged)
                return
            number.pullBy(heldAt - mouse.y, Tokens.turnedClockDragStep)
            heldAt = mouse.y
        }
        onClicked: mouse => {
            const by = number.stepAt(mouse.y)
            if (!dragged && by !== 0)
                number.turned(by)
        }
    }
    WheelHandler {
        enabled: number.turnable
        target: null
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            const fingers = event.phase !== Qt.NoScrollPhase
            if (event.phase === Qt.ScrollBegin || fingers !== number.pulledByFingers)
                number.pull = 0
            number.pulledByFingers = fingers
            if (fingers)
                number.pullBy(event.pixelDelta.y, Tokens.turnedClockWheelStep)
            else
                number.pullBy(event.angleDelta.y, Tokens.wheelNotch)
        }
    }
    FocusRing {
        visible: number.activeFocus
        around: ground
        cornerRadius: ground.radius
    }
}
