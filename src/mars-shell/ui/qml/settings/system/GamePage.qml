pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property var choices: gameTopic.data.choices ?? ({})
    readonly property bool upscalerInstalled: !!gameTopic.data.upscaler_installed
    readonly property bool overlayInstalled: !!gameTopic.data.overlay_installed
    readonly property bool upscaleOn: !!choices.upscale
    readonly property var steam: gameTopic.data.steam ?? null
    readonly property bool everyGameWrapped: !!steam && steam.games > 0 && steam.with_mars_game === steam.games
    readonly property bool canRestoreProton: !!steam?.can_restore_proton
    readonly property bool everyGameUsesIt: everyGameWrapped && (canRestoreProton || steam.ge_by_default !== false)
    readonly property var fsrRatios: ({ "0.5": 2, "0.67": 1.5, "0.77": 1.3 })
    readonly property bool seen: OnScreen.shown
    readonly property string geProtonId: "pkg:proton-ge-custom-bin"
    readonly property bool geProtonOffered: !!gameTopic.data.steam_installed && !upscalerInstalled
    readonly property bool geProtonJob: (flow.job.apps ?? []).includes(geProtonId)
    readonly property bool geProtonJobRuns: geProtonJob && !flow.jobEnded
    readonly property string geProtonFailure: geProtonJob && flow.job.stage === "failed" && flow.job.error?.code !== "canceled"
                                              ? flow.job.error?.msg ?? "" : ""
    property bool gettingGeProton: false
    readonly property string mangoHudId: "pkg:mangohud"
    readonly property bool overlayJob: (flow.job.apps ?? []).includes(mangoHudId)
    readonly property bool overlayJobRuns: overlayJob && !flow.jobEnded
    readonly property string overlayFailure: overlayJob && flow.job.stage === "failed" && flow.job.error?.code !== "canceled"
                                             ? flow.job.error?.msg ?? "" : ""
    property var overlayWaits: null
    readonly property bool failureShowsLines: (flow.job.error?.lines ?? []).length > 0
    readonly property bool gettingOverlay: overlayWaits !== null

    onGeProtonJobRunsChanged: if (!geProtonJobRuns) gettingGeProton = false
    onOverlayJobRunsChanged: if (!overlayJobRuns && gettingOverlay) overlayInstallEnded(flow.job.stage === "done" || overlayInstalled)

    function set(change: var, then: var): void {
        run("gamemode.set", change, then)
    }

    function setEveryGame(on: bool, settled: var): void {
        run("gamemode.launch_options", { on: on }, settled)
    }
    function everyGameWords(on: bool): string {
        let words = on ? "Mars adds mars-game %command% to each installed game's launch options for Upscale and the overlay."
                       : "Mars removes mars-game from installed games and keeps the rest of their launch options."
        if (on && upscalerInstalled)
            words += " GE-Proton becomes the default for Windows games. Games set to a manually installed GE-Proton switch to the packaged version."
        if (!on && canRestoreProton)
            words += " Mars restores the Proton choices it changed and keeps any choices you made later."
        return words + " If Steam is running, it closes and reopens."
    }
    function getGeProton(): void {
        gettingGeProton = true
        flow.ask("install", geProtonId)
    }
    function setOverlay(on: bool, done: var): void {
        if (on && !overlayInstalled) {
            overlayWaits = done
            if (!overlayJobRuns)
                flow.ask("install", mangoHudId)
            return
        }
        if (!on && gettingOverlay) {
            overlayWaits = null
            if (overlayJobRuns && flow.job.cancellable === true)
                Core.call("store.cancel", { job: flow.job.id }, Core.logged("gamemode: cancel MangoHud"))
        }
        set({ overlay: on }, done)
    }
    function overlayInstallEnded(installed: bool): void {
        const done = overlayWaits
        overlayWaits = null
        if (installed)
            set({ overlay: true }, done)
        else
            done(false, null)
    }
    function overlayWords(): string {
        if (overlayJobRuns)
            return Format.storeStage(flow.job)
        if (overlayFailure !== "")
            return overlayFailure
        return "Frame rate, frame times, load and watts. Right Shift + F12 hides it."
               + (overlayInstalled ? "" : " Turning it on installs MangoHud.")
    }
    function geProtonWords(): string {
        if (geProtonJobRuns)
            return Format.storeStage(flow.job)
        if (geProtonFailure !== "")
            return geProtonFailure
        return "Runs many Windows games better. It also lets Upscale work."
    }
    function upscaledSize(): string {
        const ratio = fsrRatios[String(choices.render_scale ?? 0.67)] ?? 1.5
        const pixels = Shell.devicePixelRatio(page)
        return `${Math.round(Screen.width * pixels / ratio)}×${Math.round(Screen.height * pixels / ratio)}`
    }

    function steamCount(): string {
        if (!steam || steam.games === 0)
            return "No games installed"
        if (everyGameWrapped && canRestoreProton && steam.ge_by_default === false)
            return "All games use mars-game with your Steam default"
        if (everyGameWrapped && steam.ge_by_default === false)
            return "GE-Proton isn't Steam's default yet"
        if (everyGameWrapped)
            return `All ${steam.games} games use it`
        if (steam.with_mars_game === 0)
            return "Steam closes and reopens to change this"
        return `${steam.with_mars_game} of ${steam.games} games use it`
    }

    Topic { id: gameTopic; name: "gamemode" }
    Component {
        id: failureDetails
        FailureDetails { failure: flow.job.error }
    }
    Component.onCompleted: run("gamemode.recount", {}, null)

    component ChoiceSwitch: SwitchRow {
        values: page.choices
        act: (change, done) => page.set(change, done)
    }

    PageNote {
        text: "While a game started from Steam is the window in focus."
    }
    Gap {}
    SettingsGroup {
        ChoiceSwitch {
            key: "hold_notifications"
            title: "Hold notifications"
            sub: "They wait in the notification centre. Critical ones still show."
        }
        ChoiceSwitch {
            key: "mute_clicks"
            title: "Mute key and click sounds"
        }
        ChoiceSwitch {
            key: "keep_awake"
            title: "Keep the screen awake"
            sub: "No dimming, lock or sleep, also when you play with a controller."
        }
        ChoiceSwitch {
            key: "performance_on_battery"
            title: "Performance mode on battery"
            sub: "On the charger it is already on."
        }
    }
    Header { text: "Picture" }
    PageNote {
        text: "Upscaling and the overlay need mars-game %command% in a game's Steam launch options."
    }
    Gap {}
    SettingsGroup {
        SettingsRow {
            visible: page.geProtonOffered
            title: "GE-Proton"
            sub: page.geProtonWords()
            subError: page.geProtonFailure !== "" && !page.geProtonJobRuns
            subTrail: subError && page.failureShowsLines ? failureDetails : null
            trail: Component {
                ProgressButton {
                    label: "Get"
                    busy: page.geProtonJobRuns || geProtonPlanning.shown
                    progress: page.geProtonJobRuns && flow.job.fraction !== null && flow.job.fraction !== undefined ? flow.job.fraction : -1
                    cancellable: page.geProtonJobRuns && flow.job.cancellable === true
                    onClicked: page.getGeProton()
                    onCancelled: Core.call("store.cancel", { job: flow.job.id }, Core.logged("gamemode: cancel GE-Proton"))
                }
            }
        }
        SettingsRow {
            visible: page.steam !== null
            title: "Use for every game"
            sub: page.steamCount()
            busy: !!page.steam && page.steam.busy
            enabled: !!page.steam && page.steam.games > 0 && !page.steam.busy
            trail: Component {
                Switch {
                    checked: page.everyGameUsesIt
                    asks: (on, answered) => confirmDialog.askWithAnswer(on ? "Use mars-game for every game?" : "Stop using mars-game?",
                                                                        page.everyGameWords(on), "Close Steam and continue", answered)
                    act: (on, done) => page.setEveryGame(on, done)
                }
            }
        }
        SettingsRow {
            nested: true
            visible: !page.everyGameUsesIt && (page.canRestoreProton || (page.steam?.with_mars_game ?? 0) > 0)
            enabled: !page.steam?.busy
            title: "Stop using mars-game…"
            titleColor: Theme.accent
            clickable: true
            onClicked: confirmDialog.ask("Stop using mars-game?", page.everyGameWords(false), "Close Steam and continue",
                                         () => page.setEveryGame(false, null))
        }
        ChoiceSwitch {
            key: "upscale"
            title: "Upscale"
            sub: page.upscalerInstalled ? "Windows games on GE-Proton draw fewer pixels and are scaled up to the screen: more frames, a softer picture." : "GE-Proton isn't installed"
            enabled: page.upscalerInstalled
        }
        SettingsRow {
            nested: true
            title: "Render scale"
            sub: `In the game, choose Fullscreen and ${page.upscaledSize()}`
            visible: page.upscaleOn && page.upscalerInstalled
            trail: Component {
                PillRow {
                    choices: [{ key: 0.5, name: "Performance" }, { key: 0.67, name: "Balanced" }, { key: 0.77, name: "Quality" }]
                    chosen: page.choices.render_scale ?? null
                    act: (key, done) => page.set({ render_scale: key }, done)
                }
            }
        }
        SettingsRow {
            title: "Performance overlay"
            sub: page.overlayWords()
            subError: page.overlayFailure !== "" && !page.overlayJobRuns
            subTrail: subError && page.failureShowsLines ? failureDetails : null
            busy: page.gettingOverlay || page.overlayJobRuns
            trail: Component {
                Switch {
                    checked: !!page.choices.overlay && page.overlayInstalled
                    act: (on, done) => page.setOverlay(on, done)
                }
            }
        }
    }
    Pending { id: geProtonPlanning; active: StorePlanning.id === page.geProtonId }
    aside: [
        ConfirmDialog { id: confirmDialog },
        PlanFlow {
            id: flow
            follows: page.seen || page.gettingGeProton || page.gettingOverlay
            seeing: page.seen
            onDropped: {
                page.gettingGeProton = false
                if (page.gettingOverlay)
                    page.overlayInstallEnded(false)
            }
        }
    ]
}
