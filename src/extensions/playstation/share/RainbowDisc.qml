import QtQuick

Canvas {
    id: disc

    readonly property int parts: 12

    onPaint: {
        const pen = getContext("2d")
        const middle = width / 2
        pen.reset()
        const wheel = pen.createConicalGradient(middle, height / 2, Math.PI / 2)
        for (let part = 0; part <= parts; part++)
            wheel.addColorStop(part / parts, Qt.hsva(part % parts / parts, 0.85, 1, 1))
        pen.fillStyle = wheel
        pen.beginPath()
        pen.arc(middle, height / 2, middle, 0, 2 * Math.PI)
        pen.fill()
    }
}
