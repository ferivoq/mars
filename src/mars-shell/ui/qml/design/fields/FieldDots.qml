pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: dots

    required property TextInput input
    required property string mark
    readonly property rect caretAt: input.cursorRectangle
    readonly property real size: glyph.tightBoundingRect.height

    TextMetrics {
        id: glyph
        font: dots.input.font
        text: dots.mark
    }
    TypedDots {
        id: typed
        input: dots.input
    }
    Connections {
        target: dots.input
        function onTextChanged(): void { typed.match() }
    }
    Component.onCompleted: typed.match()

    Repeater {
        model: typed
        delegate: TypedDot {
            required property int index
            size: dots.size
            x: dots.caretAt.x + (index - dots.input.cursorPosition + 0.5) * glyph.advanceWidth - size / 2
            y: dots.caretAt.y + (dots.caretAt.height - size) / 2
            color: Theme.fg
        }
    }
}
