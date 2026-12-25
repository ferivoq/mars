pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: rows

    required property PlayFacts facts
    required property PlayChanges changes
    required property Menu menu
    property var game: null
    property bool nested: false
    property int nestedInset: Tokens.textIndent
    property bool atStart: true
    property bool whilePlaying: true
    property var live: null
    readonly property string playingWords: live === null ? "" : live ? "Changes right away, only in this game" : "Changes the next time it starts"
    readonly property var picture: facts.pictureOf(game)
    readonly property string tool: facts.toolOf(game)
    readonly property bool onLinux: facts.runsOnLinux(game)

    width: parent ? parent.width : implicitWidth

    function upscaleWords(): string {
        if (onLinux)
            return "Not for the Linux version of a game"
        if (!facts.upscales(game))
            return "Needs GE-Proton. Choose a level to switch to it."
        if (picture.upscale === "off")
            return "Smoother play, but a softer picture. Windows games only."
        return `In ${game === null ? "each" : "the"} game’s settings, choose Fullscreen and ${upscaledSize()}`
    }
    function upscaledSize(): string {
        const share = Shell.devicePixelRatio(rows) / facts.levelRatios[picture.upscale]
        return `${Math.round(Screen.width * share)}×${Math.round(Screen.height * share)}`
    }
    function limitWords(): string {
        if (picture.frame_limit > 0)
            return `Up to ${picture.frame_limit} frames a second`
        return facts.hasBattery ? "A limit saves battery and keeps the fans quieter" : "A limit keeps the fans quieter"
    }

    PictureRow {
        rows: rows
        key: "upscale"
        visible: rows.atStart
        groupItem: rows.nested ? this : rows
        title: "Upscale"
        words: rows.upscaleWords()
        enabled: !rows.onLinux
        choices: rows.facts.levels
        chosen: rows.picture.upscale
    }
    LatestDlssRow {
        rows: rows
        visible: rows.atStart && rows.facts.listed.latest_dlss === true
    }
    PictureRow {
        rows: rows
        key: "frame_limit"
        visible: rows.whilePlaying
        groupItem: rows.nested || rows.atStart ? this : rows
        title: "Frame limit"
        words: rows.playingWords !== "" ? rows.playingWords : rows.limitWords()
        choices: rows.facts.limitsWith(rows.picture.frame_limit)
        chosen: rows.picture.frame_limit
    }
    PictureRow {
        rows: rows
        key: "overlay"
        visible: rows.whilePlaying
        title: "Performance overlay"
        words: rows.picture.overlay !== "off" && rows.live !== false ? "Press Right Shift + F12 to hide or show it"
             : rows.playingWords !== "" ? rows.playingWords : "Shows the frame rate in a corner of the game"
        choices: rows.facts.overlays
        chosen: rows.picture.overlay
    }
    PictureRow {
        rows: rows
        key: "graphics_chip"
        visible: rows.atStart && rows.facts.chips.length > 1
        title: "Graphics chip"
        words: rows.picture.graphics_chip === "dedicated" ? "Faster, but uses more battery" : "Slower, but saves battery"
        choices: rows.facts.chips
        chosen: rows.picture.graphics_chip
    }
    RunEveryGameWithRow {
        rows: rows
        visible: rows.atStart && rows.game === null
    }
    RunGameWithRow {
        rows: rows
        visible: rows.atStart && rows.game !== null
    }
}
