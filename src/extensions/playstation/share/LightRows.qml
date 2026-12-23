pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Group {
    id: rows

    required property AccessoryState pad

    readonly property var colour: pad.control("colour")
    readonly property var brightness: pad.control("brightness")
    readonly property var colours: colour?.options ?? []
    readonly property var shownColour: colours.find(option => option.key === picked.shown) ?? null
    readonly property bool cycling: !!shownColour?.cycles
    readonly property real turnMs: 12000
    property real hue: 0
    readonly property color cycled: Qt.hsva(hue, 1, 1, 1)
    readonly property color shownRgb: cycling ? cycled : shownColour?.rgb ?? "black"
    readonly property real most: brightness?.max ?? 1
    readonly property real shownBrightness: level.snappedValue / most

    width: parent ? parent.width : implicitWidth

    Timer {
        interval: 100
        repeat: true
        triggeredOnStart: true
        running: rows.cycling && rows.visible
        onTriggered: rows.hue = Date.now() % rows.turnMs / rows.turnMs
    }

    HeldPick {
        id: picked
        oneAtATime: true
        inEffect: rows.colour?.chosen ?? ""
    }

    SettingsRow {
        title: "Colour"
        size: "short"
        value: rows.shownColour?.name ?? ""
        sub: rows.pad.trouble("colour")
        subTone: "danger"
        below: Component {
            Row {
                id: discs
                objectName: "playstation.colour"
                readonly property real gap: rows.colours.length > 1 ? (width - rows.colours.length * 26) / (rows.colours.length - 1) : 0
                width: parent ? parent.width : implicitWidth
                spacing: Math.min(gap, 14)
                Repeater {
                    model: rows.colours
                    Swatch {
                        id: swatch
                        required property var modelData
                        objectName: "playstation.colour." + modelData.key
                        colour: modelData.cycles ? rows.cycled : modelData.rgb
                        tip: modelData.name
                        chosen: modelData.key === picked.shown
                        busy: picked.holds(modelData.key)
                        onPicked: picked.choose(modelData.key, (asked, done) => rows.pad.change("colour", asked, done))
                        RainbowDisc {
                            anchors.fill: parent
                            visible: swatch.modelData.cycles && !swatch.busy
                        }
                    }
                }
            }
        }
    }
    SliderRow {
        id: level
        objectName: "playstation.brightness"
        title: "Brightness"
        value: snappedValue > 0 ? `${Math.round(snappedValue / rows.most * 100)}%` : "Off"
        sub: rows.pad.trouble("brightness")
        subTone: "danger"
        position: rows.brightness?.value ?? 0
        to: rows.most
        step: 1
        act: (asked, done) => rows.pad.change("brightness", asked, done)
    }
}
