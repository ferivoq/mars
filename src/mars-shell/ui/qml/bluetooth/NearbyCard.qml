pragma ComponentBehavior: Bound
import QtQuick

BarCard {
    id: nearbyCard
    name: "bluetooth-nearby"
    item: "bluetooth"

    readonly property var near: nearbyTopic.data
    readonly property string step: near.step ?? ""
    readonly property var ask: prompts.list.find(p => p.kind.startsWith("bt.") && p.device === near.device) ?? null
    readonly property bool typing: !!ask && (ask.kind === "bt.pin" || ask.kind === "bt.passkey")
    readonly property var stepWords: ({
        connecting: "Connecting…",
        connected: "Connected",
        failed: near.error ?? "Couldn't connect"
    })

    function reply(what: string): var { return Core.logged(`bluetooth-nearby: ${what}`) }

    up: !!near.on
    keyboard: typing ? LayerSurface.KeyboardOnDemand : LayerSurface.KeyboardNone
    onTypingChanged: if (typing) Qt.callLater(asking.focusAnswer)

    Topic { id: nearbyTopic; name: "bluetooth-nearby" }
    Topic { id: prompts; name: nearbyCard.up ? "prompts" : "" }

    Column {
        width: parent.width
        spacing: Tokens.fieldGap
        DevicePicture {
            anchors.horizontalCenter: parent.horizontalCenter
            width: Tokens.nearbyPicture
            height: Tokens.nearbyPicture
            picture: nearbyCard.near.picture ?? ""
            intro: nearbyCard.near.intro ?? ""
            subject: nearbyCard.near.full_name ?? ""
        }
        Txt {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: "title"
            elide: Text.ElideRight
            text: nearbyCard.near.full_name ?? ""
        }
        Txt {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            role: nearbyCard.step === "failed" ? "danger" : "sub"
            text: nearbyCard.stepWords[nearbyCard.step] ?? (nearbyCard.near.kind ?? "")
        }
        PairingAsk {
            id: asking
            width: parent.width
            visible: nearbyCard.ask !== null
            question: nearbyCard.ask ?? ({ kind: "", name: "", code: "" })
            onAnswered: text => Core.call("prompt.answer", { id: nearbyCard.ask.id, text: text, ok: true }, nearbyCard.reply("answer"))
            onCancelled: Core.call("prompt.cancel", { id: nearbyCard.ask.id }, nearbyCard.reply("cancel"))
        }
        ActionPills {
            width: parent.width
            visible: nearbyCard.ask === null && nearbyCard.step !== "connected"
            Button {
                objectName: "bluetooth.nearby.dismiss"
                text: nearbyCard.step === "failed" ? "Close" : "Not Now"
                onClicked: Core.call("bluetooth-nearby.dismiss", {}, nearbyCard.reply("dismiss"))
            }
            Button {
                objectName: "bluetooth.nearby.connect"
                kind: "primary"
                text: "Connect"
                visible: nearbyCard.step === "offered"
                onClicked: Core.call("bluetooth-nearby.connect", {}, nearbyCard.reply("connect"))
            }
        }
    }
}
