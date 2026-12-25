import QtQuick

QtObject {
    id: standing

    required property var extension
    required property var reported
    required property var devices
    required property bool bluetoothOff

    readonly property int longestNameOnButton: 24
    readonly property string name: extension.name ?? extension.id ?? ""
    readonly property bool on: extension.on === true
    readonly property bool stopped: on && reported?.stopped === true
    readonly property var line: on && !stopped ? reported?.line ?? null : null
    readonly property bool needsYou: line?.needs_you === true
    readonly property var layers: (extension.parts ?? []).map(part => part.layer)
    readonly property bool controlsDevices: layers.includes("device")
    readonly property string purpose: extension.line || (extension.devices ? `For ${extension.devices}` : extension.summary ?? "")
    readonly property var reached: devices.filter(device => device.connected || device.wired)
    readonly property var away: devices.filter(device => !device.connected && !device.wired)
    readonly property var connecting: away.find(device => device.busy === "connecting") ?? null
    readonly property var unreachable: away.find(device => (device.error ?? "") !== "") ?? null
    readonly property bool noneReachable: connecting === null && unreachable !== null && reached.length === 0
    readonly property bool saysDevices: on && !stopped && line === null && controlsDevices && !bluetoothOff && devices.length > 0
    readonly property string words: said()
    readonly property string tone: stopped || (saysDevices && noneReachable) ? "danger" : needsYou ? "attention" : ""
    readonly property string action: nextAction()
    readonly property string actionLabel: labelOf(action)

    function said(): string {
        if (!on)
            return "Off"
        if (stopped)
            return "Stopped working"
        if (line !== null)
            return line.text
        return saysDevices ? devicesSaid() : purpose
    }
    function devicesSaid(): string {
        if (connecting !== null)
            return `Connecting to ${connecting.name}`
        if (noneReachable)
            return `${unreachable.name}: ${unreachable.error}`
        if (reached.length === 0)
            return devices.length === 1 ? `${devices[0].name}, not connected` : `${devices.length} devices, none connected`
        return reached.length === 1 ? `${reached[0].name}, connected` : `${reached.length} devices connected`
    }
    function nextAction(): string {
        if (!on)
            return "turn_on"
        if (stopped)
            return "start_again"
        if (line !== null && (line.button ?? null) !== null)
            return "line"
        if (layers.includes("panel"))
            return "open_panel"
        if (!controlsDevices)
            return ""
        if (reached.length > 0)
            return "open_controls"
        if (bluetoothOff)
            return "turn_on_bluetooth"
        return away.length > 0 ? "connect" : ""
    }
    function withName(verb: string, thing: string): string {
        return thing.length <= longestNameOnButton ? `${verb} ${thing}` : verb
    }
    function labelOf(wanted: string): string {
        switch (wanted) {
        case "turn_on": return "Turn On"
        case "start_again": return "Start Again"
        case "line": return line.button.label
        case "open_panel": return withName("Open", name)
        case "open_controls": return "Open Controls"
        case "turn_on_bluetooth": return "Turn On Bluetooth"
        case "connect": return away.length === 1 ? withName("Connect", away[0].name) : "Connect…"
        }
        return ""
    }
}
