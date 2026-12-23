pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: accessory

    required property var device
    required property var extension
    required property string topicName
    required property string objectPrefix
    property string noun: held?.noun ?? nounOf(device.product?.kind ?? "")
    property bool plural: noun.endsWith("s")

    readonly property string ringControl: "ring"
    readonly property string thisOne: plural ? "these" : "this"
    readonly property string isNot: plural ? "aren't" : "isn't"
    readonly property string deviceId: device.id
    readonly property bool connected: !!device.connected || !!device.wired
    readonly property var held: connected ? (topic.data[deviceId] ?? null) : null
    readonly property string link: held ? held.link : "connecting"
    readonly property bool ready: link === "ready"
    readonly property bool needsSetUp: connected && link === "needs_setup"
    readonly property bool unreachable: link === "failed" || (needsSetUp && setUpRefused)
    readonly property string turnedDown: `The ${noun} turned this down`
    readonly property string notice: !connected ? `The ${noun} ${isNot} connected.`
                                   : unreachable ? `Couldn't reach the ${noun}.`
                                   : link === "unsupported" ? `Mars can't change settings on ${thisOne} ${noun} yet.`
                                   : needsSetUp ? `Setting up the ${noun}…`
                                   : ready ? "" : `Connecting to the ${noun}…`
    readonly property string picture: device.product?.picture ?? ""
    readonly property string intro: device.product?.intro ?? ""

    readonly property var battery: held ? held.battery ?? ({ single: device.battery ?? null }) : ({})
    readonly property var charging: held ? held.charging ?? ({ single: !!device.charging }) : ({})
    readonly property var switches: ready ? (held.switches ?? ({})) : ({})
    readonly property var about: ready ? (held.about ?? []) : []
    readonly property bool ringing: ready && !!held.ringing
    readonly property var declined: ready ? (held.refused ?? null) : null

    property string refused
    property string refusedCode
    property bool retrying: false
    property string setUpAskedFor
    property bool setUpRefused: false

    readonly property Topic topic: Topic { name: accessory.extension.topic(accessory.topicName) }

    function nounOf(kind: string): string {
        switch (kind) {
        case "Headphones":
        case "Open-Ear Headphones": return "headphones"
        case "Neckband": return "neckband"
        case "Speaker": return "speaker"
        default: return "earbuds"
        }
    }
    function control(key: string): var {
        return ready ? (held[key] ?? null) : null
    }
    function chosenName(choice: var): string {
        return choice?.options.find(option => option.key === choice.chosen)?.name ?? ""
    }
    function reports(rows: var): bool {
        return rows.some(row => accessory.switches[row.control] !== undefined)
    }
    function refuses(control: string): bool {
        return refused === control || declined?.control === control
    }
    function trouble(control: string): string {
        if (!refuses(control))
            return ""
        if (refused !== control)
            return declined.message ?? turnedDown
        switch (refusedCode) {
        case "denied": return turnedDown
        case "timeout": return `The ${noun} didn't answer`
        case "failed": return `The link to the ${noun} broke`
        case "unavailable": return `The ${noun} ${isNot} ${connected ? "ready yet" : "connected"}`
        default: return control === ringControl ? `Couldn't ring the ${noun}` : "Couldn't change this"
        }
    }
    function send(verb: string, control: string, args: var, done: var): void {
        refused = ""
        extension.call(verb, args, (ok, reply) => {
            if (!ok && reply?.code !== "busy") {
                accessory.refusedCode = reply?.code ?? ""
                accessory.refused = control
            }
            if (done)
                done(ok, reply)
        })
    }
    function change(control: string, value: var, done: var): void {
        send("set", control, { device: deviceId, control: control, value: value }, done)
    }
    function ring(on: bool): void {
        send("ring", ringControl, { device: deviceId, on: on }, null)
    }
    function retry(): void {
        if (needsSetUp) {
            setUp()
            return
        }
        retrying = true
        extension.call("retry", { device: deviceId }, () => {
            accessory.retrying = false
        })
    }

    function setUp(): void {
        const asked = deviceId
        setUpAskedFor = asked
        setUpRefused = false
        extension.call("set_up", { device: asked }, ok => {
            if (accessory.setUpAskedFor === asked)
                accessory.setUpRefused = !ok
        })
    }
    function setUpIfNeeded(): void {
        if (!needsSetUp) {
            setUpAskedFor = ""
            setUpRefused = false
        } else if (setUpAskedFor !== deviceId) {
            setUp()
        }
    }

    onDeviceIdChanged: {
        refused = ""
        setUpIfNeeded()
    }
    onNeedsSetUpChanged: setUpIfNeeded()
    Component.onCompleted: setUpIfNeeded()
}
