pragma ComponentBehavior: Bound
import QtQuick

Popover {
    id: bt
    name: "bluetooth"
    contentReady: devices.ready && prompts.ready

    readonly property int cardWidth: 340
    readonly property int listMax: 560

    readonly property var adapter: info.data
    readonly property bool on: !!adapter.on
    property string detail: ""
    property string introducing: ""

    readonly property var mine: devices.list.filter(d => d.group === "mine")
    readonly property var others: devices.list.filter(d => d.group === "others")
    readonly property var selected: detail !== "" ? (mine.find(d => d.id === detail) ?? null) : null
    readonly property bool selectedGone: detail !== "" && info.ready && devices.ready && (selected === null || !on)

    readonly property var ask: prompts.list.find(p => p.kind.startsWith("bt.")) ?? null
    readonly property bool pairing: devices.list.some(d => d.busy === "pairing")
    readonly property bool lookingAgain: !!adapter.looking_again

    function reply(what: string): var { return Core.logged(`bluetooth: ${what}`) }
    function activate(d: var): void {
        if (d.busy)
            return
        if (!d.paired)
            Core.call("bluetooth.pair", { device: d.id }, reply("pair"))
        else if (d.wired)
            openDetails(d)
        else if (d.connected)
            Core.call("bluetooth.disconnect", { device: d.id }, reply("disconnect"))
        else
            Core.call("bluetooth.connect", { device: d.id }, reply("connect"))
    }
    function pairAgain(d: var): void {
        Core.call("bluetooth.pair_again", { device: d.id }, reply("pair again"))
    }
    function stopLookingAgain(): void {
        Core.call("bluetooth.cancel_pair", {}, reply("stop pairing again"))
    }
    function answer(text: string): void {
        if (ask)
            Core.call("prompt.answer", { id: ask.id, text: text, ok: true }, reply("answer"))
    }
    function cancelPairing(): void {
        if (ask)
            Core.call("prompt.cancel", { id: ask.id }, reply("cancel"))
        else if (pairing)
            Core.call("bluetooth.cancel_pair", {}, reply("cancel pairing"))
    }
    property SettingsRow asker: null
    function reveal(row: SettingsRow): void {
        asker = row
        askFocus.restart()
    }
    Timer {
        id: askFocus
        interval: 0
        onTriggered: {
            const row = bt.asker
            const box = row ? row.belowItem as PairingAsk : null
            if (box)
                box.focusAnswer()
            if (row)
                list.reveal(row, false)
        }
    }
    function openDetails(d: var): void {
        detail = d.id
        introducing = "details"
        pages.enter("details")
    }
    function openControls(d: var): void {
        detail = d.id
        introducing = "controls"
        pages.enter("controls")
    }
    function openControlsFromDetails(): void {
        introducing = ""
        pages.enter("controls")
    }

    onClosing: cancelPairing()
    function startAt(device: string): void {
        detail = device
        introducing = device !== "" ? "controls" : ""
        pages.startAt(device !== "" ? "controls" : "main")
    }

    onOpening: words => startAt(words?.[0] ?? "")
    onAgain: words => {
        if ((words?.length ?? 0) > 0)
            startAt(words[0])
    }
    onKeyPressed: event => {
        if (event.key !== Qt.Key_Escape)
            return
        if (ask || pairing) {
            cancelPairing()
            event.accepted = true
        } else if (lookingAgain) {
            stopLookingAgain()
            event.accepted = true
        } else
            event.accepted = pages.stepBack()
    }
    onSelectedGoneChanged: if (selectedGone) pages.home()

    Topic { id: info; name: "bluetooth" }
    Topic { id: devices; name: bt.inUse ? "bluetooth.devices" : "" }
    Topic { id: prompts; name: bt.inUse ? "prompts" : "" }

    Menu { id: menu }

    component DeviceRow: SettingsRow {
        id: dr
        required property var device
        readonly property bool reachable: !!device.connected || !!device.wired
        objectName: "bluetooth.device." + device.name
        size: "tall"
        indent: true
        title: device.name
        lead: device.glyph
        leadClass: reachable ? "badge on" : "badge"
        sub: device.sub ?? ""
        subTrail: reachable && device.battery != null ? charge : null
        clickable: true
        readonly property bool asking: !!bt.ask && bt.ask.device === device.id
        pending: !!device.busy
        busy: !!device.busy && !asking
        subTone: !!device.error && !device.busy ? "danger" : ""
        onClicked: bt.activate(device)
        below: asking ? askBox : device.forgot && !device.busy ? againBox : null
        onAskingChanged: if (asking) bt.reveal(dr)
        Component {
            id: askBox
            PairingAsk {
                question: bt.ask
                onAnswered: text => bt.answer(text)
                onCancelled: bt.cancelPairing()
            }
        }
        Component {
            id: againBox
            PairAgain {
                onRequested: bt.pairAgain(dr.device)
            }
        }
        Component {
            id: charge
            Row {
                spacing: Tokens.controlGap
                BatteryMark {
                    anchors.verticalCenter: parent.verticalCenter
                    level: dr.device.battery
                    charging: !!dr.device.charging
                    low: !!dr.device.low
                    critical: !!dr.device.critical
                }
                Txt { role: "meta"; num: true; text: dr.device.battery + "%" }
            }
        }
        trail: device.info ? pageButtons : null
        Component {
            id: pageButtons
            Row {
                spacing: Tokens.controlGap
                Button {
                    objectName: "bluetooth.gear." + dr.device.name
                    visible: dr.reachable && !!dr.device.product?.extension
                    kind: "icon"
                    glyph: Tokens.glyphSettings
                    tip: "Controls"
                    onClicked: bt.openControls(dr.device)
                }
                Button { objectName: "bluetooth.info." + dr.device.name; kind: "icon"; glyph: Tokens.glyphInfo; onClicked: bt.openDetails(dr.device) }
            }
        }
    }

    PanelCard {
        id: card
        cardWidth: bt.cardWidth

        Pages {
            id: pages
            width: card.contentWidth
            mainName: "Bluetooth"
            onPageLeft: name => {
                if (name === bt.introducing)
                    bt.introducing = ""
            }

            Page {
                name: "main"
                Column {
                    width: parent.width
                    Group {
                        width: parent.width
                        SettingsRow {
                            id: hero
                            size: "tall"
                            title: "Bluetooth"
                            titleStrong: true
                            lead: bt.adapter.glyph ?? Tokens.glyphBluetoothOff
                            leadClass: bt.on ? "badge on" : "badge"
                            sub: bt.adapter.sub ?? ""
                            trail: Component {
                                Switch {
                                    objectName: "bluetooth.power"
                                    checked: !!bt.adapter["switch"]
                                    enabled: !!bt.adapter.switchable
                                    act: (on, done) => Core.call("bluetooth.power", { on: on }, (ok, r) => { bt.reply("power")(ok, r); done(ok, r) })
                                }
                            }
                        }
                    }

                    ScrollBox {
                        id: list
                        width: parent.width
                        maxHeight: bt.listMax
                        visible: bt.on
                        Header { text: "My Devices"; visible: bt.mine.length > 0 }
                        Group {
                            width: parent.width
                            visible: bt.mine.length > 0
                            Repeater {
                                model: bt.mine
                                DeviceRow { required property var modelData; device: modelData }
                            }
                        }
                        Header { text: "Other Devices"; busy: !!bt.adapter.discovering }
                        Group {
                            width: parent.width
                            visible: bt.others.length > 0
                            Repeater {
                                model: bt.others
                                DeviceRow { required property var modelData; device: modelData }
                            }
                        }
                        Footer {
                            visible: bt.others.length === 0
                            bottomPadding: 4
                            text: bt.adapter.others_empty ?? ""
                        }
                    }

                    EmptyState {
                        visible: !!bt.adapter.unavailable
                        tone: "danger"
                        text: bt.adapter.unavailable ? `Bluetooth is unavailable. ${bt.adapter.unavailable}` : ""
                    }
                    Column {
                        width: parent.width
                        visible: bt.lookingAgain && bt.on
                        spacing: Tokens.fieldGap
                        Footer { text: bt.adapter.note ?? "" }
                        ActionPills {
                            x: Tokens.rowInset
                            width: parent.width - 2 * Tokens.rowInset
                            Button {
                                objectName: "bluetooth.again.cancel"
                                text: "Cancel"
                                onClicked: bt.stopLookingAgain()
                            }
                        }
                    }
                    Footer {
                        visible: !!bt.adapter.error
                        tone: "danger"
                        text: bt.adapter.error ?? ""
                    }
                }
            }

            Page {
                name: "details"
                title: bt.selected ? bt.selected.name : ""
                backName: "Details"
                Column {
                    width: parent.width
                    DevicePicture {
                        anchors.horizontalCenter: parent.horizontalCenter
                        visible: !!bt.selected && !!bt.selected.product && !!bt.selected.product.picture
                        width: Tokens.devicePicture
                        height: visible ? Tokens.devicePicture : 0
                        picture: bt.selected && bt.selected.product ? bt.selected.product.picture : ""
                        intro: bt.introducing === "details" ? bt.selected?.product?.intro ?? "" : ""
                        subject: bt.selected?.id ?? ""
                        replays: true
                    }
                    Group {
                        width: parent.width
                        SettingsRow {
                            objectName: "bluetooth.detail.connect"
                            visible: !bt.selected?.wired
                            title: bt.selected && bt.selected.connected ? "Disconnect" : "Connect"
                            titleColor: Theme.accent
                            clickable: true
                            onClicked: if (bt.selected) Core.call(bt.selected.connected ? "bluetooth.disconnect" : "bluetooth.connect", { device: bt.selected.id }, bt.reply("connect"))
                        }
                        SettingsRow {
                            objectName: "bluetooth.detail.controls"
                            visible: !!bt.selected?.product?.extension
                            title: "Controls"
                            chevron: true
                            clickable: true
                            onClicked: bt.openControlsFromDetails()
                        }
                    }
                    Item { width: 1; height: 14 }
                    Group {
                        width: parent.width
                        SettingsRow { title: "Type"; value: bt.selected ? bt.selected.kind : ""; valueNum: true }
                        SettingsRow { title: "Model"; visible: !!bt.selected && !!bt.selected.product && !!bt.selected.product.id; value: bt.selected && bt.selected.product ? bt.selected.product.name : "" }
                        SettingsRow { title: "Battery"; visible: !!bt.selected && bt.selected.battery != null; value: bt.selected && bt.selected.battery != null ? bt.selected.battery + "%" : ""; valueNum: true }
                        SettingsRow { title: "Address"; value: bt.selected ? bt.selected.address : ""; valueNum: true }
                    }
                    Item { width: 1; height: 14 }
                    Group {
                        width: parent.width
                        SettingsRow {
                            id: forget
                            objectName: "bluetooth.detail.forget"
                            title: "Forget This Device"
                            titleColor: Theme.red
                            clickable: true
                            onClicked: menu.confirm(forget, "Forget", "Forget this device?", () => {
                                if (bt.selected)
                                    Core.call("bluetooth.forget", { device: bt.selected.id }, bt.reply("forget"))
                                pages.stepBack()
                            })
                        }
                    }
                }
            }

            Page {
                name: "controls"
                title: controls.device?.name ?? ""
                backName: "Controls"
                holdsNested: true
                DeviceControls {
                    id: controls
                    objectName: "bluetooth.controls"
                    width: parent.width
                    row: bt.selected
                    introduces: bt.introducing === "controls"
                    maxHeight: bt.listMax
                }
            }
        }
    }
}
