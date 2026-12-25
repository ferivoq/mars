pragma ComponentBehavior: Bound
import QtQuick

Sheet {
    id: ask
    name: "call-ask"

    property string link
    property var number: null
    property bool unreadable: false
    property string pickedSim
    readonly property var phone: phoneTopic.data
    readonly property string device: phone.device_name ?? ""
    readonly property var sims: phone.sims ?? []
    readonly property var needs: phone.needs ?? []
    readonly property bool canCall: phone.on === true
    readonly property bool picksSim: canCall && sims.length > 1
    readonly property string sim: pickedSim !== "" ? pickedSim : phone.default_sim ?? ""
    readonly property string simLabel: sims.find(choice => choice.id === sim)?.label ?? ""
    readonly property bool offersCall: canCall && number !== null
    readonly property string problem: dialer.refusal === "unavailable" && !canCall ? "" : dialer.problem
    onSimsChanged: if (!sims.some(choice => choice.id === pickedSim)) pickedSim = ""

    function read(text: string): void {
        Core.call("inbox.phone_number", { text: text }, (ok, reply) => {
            if (text !== ask.link)
                return
            if (ok)
                ask.number = reply
            else
                ask.unreadable = true
        })
    }
    function unavailable(): string {
        if (device === "")
            return "No phone is linked. Link one in Devices to call from this laptop."
        if (phone.linked !== true)
            return `${device} isn't linked right now.`
        if (needs.includes("phone_calls"))
            return `To call from this laptop, allow Phone calls for Mars Link on ${device}.`
        return `${device} has no SIM to call from.`
    }
    function simChoices(): var {
        return sims.map(choice => choice.id === sim ? [choice.label, () => ask.pickedSim = choice.id, "current"]
                                                    : [choice.label, () => ask.pickedSim = choice.id])
    }
    function call(): void {
        dialer.dial(number.number, picksSim ? sim : "")
    }
    function begin(args: var): void {
        link = args[0] ?? ""
        number = null
        unreadable = false
        dialer.reset()
        pickedSim = ""
        read(link)
    }

    onOpening: args => ask.begin(args)
    onOpenedAgain: args => ask.begin(args)
    onGone: {
        link = ""
        number = null
        dialer.reset()
    }

    Topic { id: phoneTopic; name: ask.isOpen ? "inbox.phone" : "" }
    CallDialer { id: dialer; onPlaced: ask.close() }
    Pending { id: slow; active: dialer.busy }
    Menu { id: simMenu }

    Glass {
        Column {
            id: column
            width: Tokens.authWidth
            topPadding: Tokens.authPadTop
            leftPadding: Tokens.authPadSide
            rightPadding: Tokens.authPadSide
            bottomPadding: Tokens.authPadBottom

            readonly property real inner: width - leftPadding - rightPadding

            Txt {
                objectName: "callask.question"
                width: column.inner
                role: "headline"
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                horizontalAlignment: Text.AlignHCenter
                text: ask.number ? `Call ${ask.number.shown}?` : ask.unreadable ? "That link isn't a phone number" : "Call this number?"
            }
            Item { width: 1; height: Tokens.authLineGap; visible: nameText.visible }
            Txt {
                id: nameText
                visible: (ask.number?.name ?? "") !== ""
                width: column.inner
                role: "sub"
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
                text: ask.number?.name ?? ""
            }
            Item { width: 1; height: Tokens.authLineGap }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: Tokens.controlGap
                visible: phoneTopic.ready && !ask.unreadable
                Spinner {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: slow.shown
                    spinning: visible
                }
                Txt {
                    objectName: "callask.device"
                    width: Math.min(implicitWidth, column.inner)
                    role: "meta"
                    wrapMode: Text.Wrap
                    horizontalAlignment: Text.AlignHCenter
                    text: ask.canCall ? `On ${ask.device}` : ask.unavailable()
                }
            }
            Item { width: 1; height: Tokens.authLineGap; visible: simButton.visible }
            Button {
                id: simButton
                objectName: "callask.sim"
                visible: ask.picksSim
                anchors.horizontalCenter: parent.horizontalCenter
                most: column.inner
                glyph: Tokens.glyphPhone
                text: ask.simLabel
                tip: "The SIM this call goes out on"
                Accessible.name: `SIM: ${ask.simLabel}`
                onClicked: simMenu.under(simButton, ask.simChoices(), "Call from")
            }
            Item { width: 1; height: Tokens.authStatusAbove; visible: problemText.visible }
            Txt {
                id: problemText
                objectName: "callask.problem"
                visible: ask.problem !== ""
                width: column.inner
                role: "danger"
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignHCenter
                text: ask.problem
            }
            Item { width: 1; height: Tokens.authButtonsAbove }
            Row {
                spacing: Tokens.authButtonGap
                readonly property int buttons: ask.offersCall ? 2 : 1
                readonly property real each: (column.inner - spacing * (buttons - 1)) / buttons
                Button {
                    objectName: "callask.cancel"
                    width: parent.each
                    height: Math.max(Tokens.authButtonHeight, implicitHeight)
                    filled: true
                    text: ask.offersCall ? "Cancel" : "Close"
                    onClicked: ask.close()
                }
                Button {
                    objectName: "callask.call"
                    visible: ask.offersCall
                    width: parent.each
                    height: Math.max(Tokens.authButtonHeight, implicitHeight)
                    enabled: !dialer.busy
                    kind: "primary"
                    text: "Call"
                    onClicked: ask.call()
                }
            }
        }
    }
}
