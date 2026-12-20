pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: line

    required property var call
    required property var cameraNote
    required property real now
    required property string service
    readonly property bool group: !!call.group
    readonly property bool phone: !!call.phone
    readonly property string number: phone ? (call.line ?? "") : ""
    readonly property string place: phone && service !== "" ? `on ${service}` : service
    readonly property string kind: phone ? "Call" : group ? (call.video ? "Group video call" : "Group voice call") : (call.video ? "Video call" : "Voice call")
    readonly property string brief: call.state === "active" ? Format.clock(now - (call.since ?? now)) : stateWords()
    readonly property string text: [stateWords(), call.state === "active" && call.muted ? "muted" : "", cameraNote?.line ?? ""].filter(part => part !== "").join(" · ")

    function inCall(): int {
        return 1 + (call.people ?? []).filter(person => person[2] === "connected").length
    }
    function stateWords(): string {
        if (call.state === "ringing")
            return [`Incoming ${kind.toLowerCase()}`, number, place].filter(part => part !== "").join(" · ")
        if (call.state === "calling")
            return "Calling…"
        if (call.state === "connecting")
            return "Connecting…"
        const elapsed = Format.clock(now - (call.since ?? now))
        if (phone)
            return [kind, number, place, elapsed].filter(part => part !== "").join(" · ")
        return group ? `${kind} · ${inCall()} in the call · ${elapsed}` : `${kind} · ${elapsed}`
    }
}
