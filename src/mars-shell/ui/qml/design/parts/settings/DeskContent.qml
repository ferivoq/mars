pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: content

    required property string name
    required property real zoom

    readonly property real pad: 10
    readonly property real textSize: 10
    readonly property real lineGap: 6
    readonly property real folderWidth: 34
    readonly property real folderHeight: 26
    readonly property real folderGap: 11
    readonly property real barThick: 5
    readonly property real addressShare: 0.6
    readonly property real pictureShare: 0.4
    readonly property var terminalLines: [
        [["marsian@mars", "prompt"], [" ~ $ ls", ""]],
        [["Code  Music  Pictures", ""]],
        [["marsian@mars", "prompt"], [" ~ $ ", ""], ["cargo", "command"], [" run", ""]],
        [["   Compiling mars v0.1", "muted"]],
        [["    Finished in 2.1s", "muted"]],
        [["marsian@mars", "prompt"], [" ~ $ ▍", ""]]
    ]
    readonly property list<real> noteLines: [0.6, 0.78, 0.42, 0.7, 0.55]
    readonly property list<real> pageLines: [1, 0.8, 0.55]

    clip: true

    function ink(kind: string): color {
        return kind === "prompt" ? Theme.green : kind === "command" ? Theme.accent
            : kind === "muted" ? Theme.alpha(Theme.fg, Tokens.secondaryAlpha) : Theme.fg
    }

    Item {
        id: canvas
        width: content.zoom > 0 ? content.width / content.zoom : 0
        height: content.zoom > 0 ? content.height / content.zoom : 0
        scale: content.zoom
        transformOrigin: Item.TopLeft

        Column {
            visible: content.name === "Terminal"
            x: content.pad
            y: content.pad
            Repeater {
                model: content.terminalLines
                Row {
                    id: line
                    required property var modelData
                    Repeater {
                        model: line.modelData
                        DeskText {
                            required property var modelData
                            mono: true
                            font.pixelSize: content.textSize
                            color: content.ink(modelData[1])
                            text: modelData[0]
                        }
                    }
                }
            }
        }

        Column {
            visible: content.name === "Files"
            x: content.pad
            y: content.pad
            width: canvas.width - 2 * content.pad
            spacing: content.lineGap
            DeskText {
                font.pixelSize: content.textSize
                font.weight: Font.DemiBold
                text: "Home"
            }
            Flow {
                width: parent.width
                spacing: content.folderGap
                Repeater {
                    model: 8
                    RoundedBox {
                        width: content.folderWidth
                        height: content.folderHeight
                        radius: Tokens.smallCorner(height)
                        color: Theme.accent
                    }
                }
            }
        }

        Column {
            visible: content.name === "Notes"
            x: content.pad
            y: content.pad
            width: canvas.width - 2 * content.pad
            spacing: content.lineGap
            DeskText {
                font.pixelSize: content.textSize
                font.weight: Font.DemiBold
                text: "Groceries"
            }
            Repeater {
                model: content.noteLines
                SketchLine {
                    required property real modelData
                    length: parent.width * modelData
                    thick: content.barThick
                }
            }
        }

        Column {
            visible: content.name === "Browser"
            x: content.pad
            y: content.pad
            width: canvas.width - 2 * content.pad
            spacing: content.lineGap
            RoundedBox {
                width: parent.width * content.addressShare
                height: content.textSize + content.barThick
                radius: height / 2
                color: Theme.alpha(Theme.fg, Tokens.fill)
            }
            RoundedBox {
                width: parent.width
                height: canvas.height * content.pictureShare
                radius: Tokens.smallCorner(height)
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: Theme.purple }
                    GradientStop { position: 1; color: Theme.accent }
                }
            }
            Repeater {
                model: content.pageLines
                SketchLine {
                    required property real modelData
                    length: parent.width * modelData
                    thick: content.barThick
                }
            }
        }
    }
}
