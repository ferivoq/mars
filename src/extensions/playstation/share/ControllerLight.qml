pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: light

    required property color colour
    required property real brightness
    required property var lights

    readonly property real pictureSide: 384
    readonly property real perPixel: width / pictureSide
    readonly property color unlit: "#3a3d44"

    component Strip: Canvas {
        id: strip
        property color colour
        property real thickness

        anchors.fill: parent
        onColourChanged: requestPaint()
        onPaint: {
            const pen = getContext("2d")
            pen.reset()
            pen.scale(light.perPixel, light.perPixel)
            pen.lineWidth = strip.thickness
            pen.lineCap = "round"
            pen.lineJoin = "round"
            pen.strokeStyle = strip.colour
            pen.beginPath()
            pen.moveTo(136, 99)
            pen.quadraticCurveTo(131.5, 106, 131.8, 120)
            pen.lineTo(133.3, 145)
            pen.quadraticCurveTo(134, 152.5, 141, 153)
            pen.lineTo(152, 153.3)
            pen.moveTo(250, 99.5)
            pen.quadraticCurveTo(240, 106, 236.5, 120)
            pen.lineTo(230, 146)
            pen.quadraticCurveTo(227.5, 153.8, 221, 154)
            pen.lineTo(210, 154.2)
            pen.stroke()
        }
    }

    Strip { colour: light.unlit; thickness: 3.4 }
    Strip {
        colour: light.colour
        thickness: 12
        opacity: light.brightness * 0.28
    }
    Strip {
        colour: light.colour
        thickness: 3.4
        opacity: light.brightness
    }

    Repeater {
        model: light.lights
        Rectangle {
            required property bool modelData
            required property int index
            readonly property real side: 2.6 * light.perPixel
            x: (171 + index * 6) * light.perPixel - side / 2
            y: 157 * light.perPixel - side / 2
            width: side
            height: side
            radius: side / 2
            color: "white"
            opacity: modelData ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 180 } }
        }
    }
}
