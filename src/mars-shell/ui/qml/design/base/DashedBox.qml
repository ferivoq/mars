pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes

Shape {
    id: box

    property real radius: 0
    property color color: Theme.alpha(Theme.fg, restAlpha)
    readonly property real restAlpha: 0.22
    readonly property real dash: 4
    readonly property real line: 1.5

    preferredRendererType: Shape.CurveRenderer

    ShapePath {
        strokeWidth: box.line
        strokeColor: box.color
        strokeStyle: ShapePath.DashLine
        dashPattern: [box.dash, box.dash]
        fillColor: "transparent"
        PathRectangle {
            x: box.line / 2
            y: box.line / 2
            width: box.width - box.line
            height: box.height - box.line
            radius: box.radius
        }
    }
}
