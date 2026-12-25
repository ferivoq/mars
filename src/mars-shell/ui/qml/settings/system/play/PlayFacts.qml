pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: facts

    required property var told
    required property var listed
    property bool hasBattery: false

    readonly property string geProton: "ge_proton"
    readonly property string steamsOwn: ""
    readonly property string linuxVersion: "linux"
    readonly property string steamApp: "com.valvesoftware.Steam"
    readonly property string upscalerApp: "pkg:proton-ge-custom-bin"
    readonly property string overlayApp: listed.overlay_app ?? "pkg:mangohud"
    readonly property var levels: [{ key: "off", name: "Off" }, { key: "quality", name: "Quality" }, { key: "balanced", name: "Balanced" }, { key: "performance", name: "Performance" }]
    readonly property var levelRatios: ({ quality: 1.3, balanced: 1.5, performance: 2 })
    readonly property var overlays: [{ key: "off", name: "Off" }, { key: "frame_rate", name: "Frame Rate" }, { key: "all_stats", name: "All Stats" }]
    readonly property var things: ({ upscale: "Upscale", latest_dlss: "Latest DLSS", frame_limit: "the frame limit", overlay: "the overlay", graphics_chip: "the graphics chip" })
    readonly property var usual: ({ upscale: "off", latest_dlss: false, frame_limit: 0, overlay: "off", graphics_chip: "dedicated" })

    readonly property bool ready: listed.games !== undefined
    readonly property var every: listed.every ?? usual
    readonly property var games: listed.games ?? []
    readonly property var tools: listed.tools ?? []
    readonly property var chips: listed.chips ?? []
    readonly property bool steamReady: listed.steam_ready !== false
    readonly property var playing: listed.playing ?? null
    readonly property var playedGame: playing === null ? null : gameWith(playing.id)
    readonly property bool upscalerInstalled: told.upscaler_installed === true
    readonly property bool overlayInstalled: told.overlay_installed === true
    readonly property bool someSetUp: games.some(game => game.set_up)
    readonly property bool somethingChosen: !isUsual(every) || games.some(game => game.own !== null)
    readonly property var notSetUp: someSetUp || somethingChosen ? games.filter(game => !game.set_up) : []

    function gameWith(id: string): var {
        return games.find(game => game.id === id) ?? null
    }
    function coverOf(game: var): url {
        return game?.cover ? Shell.fileUrl(game.cover) : ""
    }
    function isUsual(picture: var): bool {
        return Object.keys(usual).every(key => picture[key] === usual[key])
    }
    function pictureOf(game: var): var {
        const chosen = game === null ? every : Object.assign({}, every, game.own ?? {})
        const shown = {}
        for (const key in usual)
            shown[key] = applies(game, key) ? chosen[key] : usual[key]
        return shown
    }
    function applies(game: var, key: string): bool {
        switch (key) {
        case "upscale": return upscales(game)
        case "latest_dlss": return listed.latest_dlss === true && !runsOnLinux(game)
        case "graphics_chip": return chips.length > 1
        }
        return overlayInstalled
    }
    function appName(app: string): string {
        return app === steamApp ? "Steam" : app === upscalerApp ? "GE-Proton" : "MangoHud"
    }
    function toolOf(game: var): string {
        if (game !== null && game.pinned !== null)
            return game.pinned
        if (game !== null && game.linux_build)
            return linuxVersion
        return listed.default_tool ?? steamsOwn
    }
    function toolName(key: string): string {
        switch (key) {
        case steamsOwn: return "Steam’s Proton"
        case linuxVersion: return "Linux Version"
        case geProton: return "GE-Proton"
        }
        return tools.find(tool => tool.key === key)?.name ?? key
    }
    function toolAfter(game: var, chosen: var): string {
        if (chosen !== null)
            return chosen
        if (game === null)
            return steamsOwn
        return game.linux_build ? linuxVersion : toolOf(null)
    }
    function toolUpscales(key: string): bool {
        return key === geProton || tools.some(tool => tool.key === key && tool.upscales)
    }
    function toolsForEveryGame(): var {
        const chosen = toolOf(null)
        const others = [geProton, steamsOwn].includes(chosen) ? [] : [chosen]
        return [geProton, steamsOwn].concat(others).map(key => ({ key: key, name: toolName(key) }))
    }
    function toolsFor(game: var): var {
        const usualTool = game.linux_build ? ["Linux Version", null] : ["Same as Every Game", null, toolName(toolOf(null))]
        return [usualTool].concat(tools.map(tool => [tool.name, tool.key]))
    }
    function toolChanges(game: var): bool {
        const runWith = listed.changing?.run_with ?? null
        return runWith !== null && (runWith.game ?? null) === (game?.id ?? null)
    }
    function runsOnLinux(game: var): bool {
        return toolOf(game) === linuxVersion
    }
    function upscales(game: var): bool {
        const key = toolOf(game)
        return toolUpscales(key) && (key !== geProton || upscalerInstalled)
    }
    function needsSetUp(game: var): bool {
        return game === null ? games.length > 0 && !someSetUp : !game.set_up
    }
    function limitsWith(chosen: int): var {
        const offered = (listed.frame_limits ?? []).concat(chosen > 0 ? [chosen] : [])
        const limits = Array.from(new Set(offered)).sort((a, b) => a - b)
        return [{ key: 0, name: "Off" }].concat(limits.map(limit => ({ key: limit, name: String(limit) })))
    }
    function ownWords(game: var): list<string> {
        const own = {}
        for (const key in game.own ?? {})
            own[key] = applies(game, key) ? game.own[key] : undefined
        const said = []
        if (own.upscale !== undefined)
            said.push(`Upscale ${own.upscale === "off" ? "off" : nameIn(levels, own.upscale)}`)
        if (own.latest_dlss !== undefined)
            said.push(own.latest_dlss ? "Latest DLSS" : "Latest DLSS off")
        if (own.frame_limit !== undefined)
            said.push(own.frame_limit > 0 ? `Up to ${own.frame_limit} fps` : "No frame limit")
        if (own.overlay !== undefined)
            said.push(own.overlay === "off" ? "No overlay" : "Overlay")
        if (own.graphics_chip !== undefined)
            said.push(nameIn(chips, own.graphics_chip))
        return said.length > 0 || game.own === null ? said : ["Own settings, all off"]
    }
    function nameIn(choices: var, key: string): string {
        return choices.find(choice => choice.key === key)?.name ?? key
    }
    function toolWords(game: var): list<string> {
        if (game.pinned === null)
            return game.linux_build ? ["Linux version"] : []
        const missesUpscale = game.own?.upscale === undefined && every.upscale !== "off" && !upscales(game)
        return [toolName(game.pinned) + (missesUpscale ? ", so no Upscale" : "")]
    }
    function summary(game: var): string {
        if (notSetUp.includes(game))
            return "Not set up yet"
        const said = ownWords(game).concat(toolWords(game))
        return said.length > 0 ? said.join(", ") : "Same as every game"
    }
}
