pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: demo

    required property var sample

    readonly property string home: "~"
    readonly property string caretBlock: "█"
    readonly property string promptMark: "➜"
    readonly property bool playing: OnScreen.shown
    readonly property var letters: Array.from(sample.command)
    property int typed: 0
    readonly property bool finished: typed > letters.length

    function play(): void {
        typed = Tokens.reducedMotion ? letters.length + 1 : 0
        if (!finished)
            keystroke.restart()
    }
    function shown(text: string): string {
        return Format.escaped(text).replace(/ /g, "&nbsp;")
    }
    function tinted(text: string, tint: color): string {
        return `<font color="${tint}">${shown(text)}</font>`
    }
    function prompt(folder: string): string {
        return `${tinted(promptMark, Theme.green)}&nbsp;${tinted(folder, Theme.accentDim)}&nbsp;`
    }
    function tintNamed(name: string): color {
        switch (name) {
        case "blue":
            return Theme.accentDim
        case "green":
            return Theme.green
        case "dim":
            return Theme.mix(Theme.bg, Theme.fg, Tokens.tertiaryAlpha)
        default:
            return Theme.fg
        }
    }
    function printed(spans: var): string {
        return spans.map(span => tinted(span.text, tintNamed(span.tint))).join("")
    }

    implicitHeight: lines.implicitHeight + 2 * Tokens.pad
    Accessible.role: Accessible.StaticText
    Accessible.name: `A terminal running ${sample.command}`
    onSampleChanged: play()
    onPlayingChanged: playing ? play() : keystroke.stop()

    component Line: Txt {
        width: lines.width
        mono: true
        textFormat: Text.StyledText
        wrapMode: Text.WrapAnywhere
        Accessible.ignored: true
    }

    Timer {
        id: keystroke
        interval: demo.typed < demo.letters.length ? Tokens.demoKeystrokeMs : Tokens.demoAnswerMs
        repeat: true
        running: false
        onTriggered: {
            demo.typed += 1
            if (demo.finished)
                stop()
        }
    }
    Column {
        id: lines
        x: Tokens.pad
        y: Tokens.pad
        width: demo.width - 2 * Tokens.pad
        spacing: Tokens.usageLineGap
        Line {
            text: demo.prompt(demo.home) + demo.shown(demo.letters.slice(0, demo.typed).join("")) + (demo.finished ? "" : demo.caretBlock)
        }
        Repeater {
            model: demo.sample.prints
            Line {
                required property var modelData
                opacity: demo.finished ? 1 : 0
                text: modelData.length > 0 ? demo.printed(modelData) : "&nbsp;"
            }
        }
        Line {
            opacity: demo.finished ? 1 : 0
            text: demo.prompt(demo.sample.ends_in !== "" ? demo.sample.ends_in : demo.home) + demo.caretBlock
        }
    }
}
