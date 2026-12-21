pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: updates

    required property bool vaur
    required property var job
    signal reviewAsked(string name, string version)

    property int generation: 0
    property bool checking: false
    property string problem
    property var result: null
    readonly property int pageSize: 5
    property int shown: pageSize
    readonly property var available: result?.updates ?? []
    readonly property bool occupied: !!job.id && !["done", "failed", "canceled"].includes(job.stage)
    readonly property bool working: job.aur_update === true && occupied
    readonly property bool failed: job.aur_update === true && job.stage === "failed"
    readonly property bool canAsk: !checking && !occupied && StorePlanning.id === ""

    function reset(): void {
        generation++
        checking = false
        result = null
        problem = ""
        shown = pageSize
    }
    function check(): void {
        if (failed)
            Core.call("store.dismiss", { job: job.id }, Core.logged("store: dismiss a failed AUR update"))
        reset()
        const mine = generation
        checking = true
        Core.call("store.aur_updates", { vaur: vaur }, (ok, reply) => {
            if (updates?.generation !== mine)
                return
            updates.checking = false
            if (ok)
                updates.result = reply
            else
                updates.problem = Format.failure(reply)
        })
    }
    function summary(): string {
        if (checking)
            return vaur ? "Checking versions with the AUR and VAUR…" : "Checking the AUR…"
        if (!result)
            return vaur ? "Share package names with the AUR and VAUR to check for reviewed updates."
                        : "Check installed community packages by name with the AUR."
        const count = Format.count(result.checked, "package checked", "packages checked")
        const parts = [count, Format.count(available.length, "update", "updates")]
        if (result.hidden)
            parts.push(`${result.hidden} without a matching VAUR review`)
        if (result.missing)
            parts.push(`${result.missing} unavailable`)
        return parts.join(" · ")
    }

    onVaurChanged: reset()
    onOccupiedChanged: if (occupied) reset()
    spacing: Tokens.controlGap

    Group {
        width: updates.width
        SettingsRow {
            size: "tall"
            titleStrong: true
            title: updates.working ? `Updating ${updates.job.title}` : "AUR updates"
            sub: updates.working ? Format.storeStage(updates.job) : updates.summary()
            busy: updates.checking
            trail: Component {
                ProgressButton {
                    enabled: updates.working || updates.canAsk
                    label: updates.problem !== "" ? "Try again" : updates.result ? "Check again" : "Check AUR"
                    busy: updates.working
                    progress: updates.working ? updates.job.fraction ?? -1 : -1
                    cancellable: updates.working && updates.job.cancellable === true
                    onClicked: updates.check()
                    onCancelled: Core.call("store.cancel", { job: updates.job.id }, Core.logged("store: cancel an AUR update"))
                }
            }
        }
        Repeater {
            model: updates.available.slice(0, updates.shown)
            SettingsRow {
                id: update
                required property var modelData
                title: modelData.package
                sub: `${modelData.from} → ${modelData.to}` + (modelData.vaur_match ? " · VAUR version match" : "")
                busy: StorePlanning.id === "pkg:" + modelData.package
                trail: Component {
                    Button {
                        enabled: updates.canAsk
                        text: "Review update"
                        onClicked: updates.reviewAsked(update.modelData.package, update.modelData.to)
                    }
                }
            }
        }
    }
    Button {
        visible: updates.shown < updates.available.length
        text: "Show more"
        kind: "link"
        onClicked: updates.shown += updates.pageSize
    }
    Txt {
        visible: text !== ""
        width: updates.width
        role: "danger"
        wrapMode: Text.Wrap
        text: updates.failed ? `Couldn't update ${updates.job.title}. ${updates.job.error?.msg ?? ""}` : updates.problem
    }
}
