pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

QtObject {
    id: buds

    required property var device

    readonly property string deviceId: device.id
    readonly property bool connected: !!device.connected
    readonly property var held: connected ? (topic.data[deviceId] ?? null) : null
    readonly property string link: held ? held.link : "connecting"
    readonly property bool ready: link === "ready"
    readonly property bool unreachable: link === "failed"
    readonly property string notice: !connected ? "The earbuds aren't connected."
                                   : unreachable ? "Couldn't reach the earbuds."
                                   : link === "unsupported" ? "Mars can't change settings on these earbuds yet."
                                   : ready ? "" : "Connecting to the earbuds…"
    readonly property string picture: device.product?.picture ?? ""

    readonly property var battery: held ? held.battery : ({})
    readonly property var charging: held ? held.charging : ({})
    readonly property var noise: ready ? (held.noise ?? null) : null
    readonly property var noiseCycle: ready ? (held.noise_cycle ?? null) : null
    readonly property var ambientLevel: ready ? (held.ambient_level ?? null) : null
    readonly property var ancLevel: ready ? (held.anc_level ?? null) : null
    readonly property var balance: ready ? (held.balance ?? null) : null
    readonly property var equalizer: ready ? (held.eq ?? null) : null
    readonly property var touchHold: ready ? (held.touch_hold ?? null) : null
    readonly property var switches: ready ? (held.switches ?? ({})) : ({})
    readonly property var about: ready ? (held.about ?? []) : []
    readonly property bool ringing: ready && !!held.ringing

    property string refused
    property string refusedCode
    property bool retrying: false

    readonly property Extension extension: Extension {}
    readonly property Topic topic: Topic { name: buds.extension.topic("buds") }

    function reports(rows: var): bool {
        return rows.some(row => buds.switches[row.control] !== undefined)
    }
    function refuses(control: string): bool {
        return refused === control
    }
    function trouble(control: string): string {
        if (!refuses(control))
            return ""
        switch (refusedCode) {
        case "timeout": return "The earbuds didn't answer"
        case "failed": return "The link to the earbuds broke"
        case "unavailable": return "The earbuds aren't connected"
        default: return control === "ring" ? "Couldn't ring the earbuds" : "Couldn't change this"
        }
    }
    function send(verb: string, control: string, args: var, done: var): void {
        refused = ""
        extension.call(verb, args, (ok, reply) => {
            if (!ok && reply?.code !== "busy") {
                buds.refusedCode = reply?.code ?? ""
                buds.refused = control
            }
            if (done)
                done(ok, reply)
        })
    }
    function change(control: string, value: var, done: var): void {
        send("set", control, { device: deviceId, control: control, value: value }, done)
    }
    function ring(on: bool): void {
        send("ring", "ring", { device: deviceId, on: on }, null)
    }
    function retry(): void {
        retrying = true
        extension.call("retry", { device: deviceId }, () => {
            buds.retrying = false
        })
    }

    onDeviceIdChanged: refused = ""
}
