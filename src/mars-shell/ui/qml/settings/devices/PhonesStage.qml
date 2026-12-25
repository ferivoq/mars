pragma ComponentBehavior: Bound
import QtQuick

Grow {
    id: stage

    required property PhonesPage page
    readonly property var link: page.link
    readonly property var session: link.pairing ?? null
    readonly property bool paired: session !== null && session.ended === "paired"
    property bool pairedFolded: false
    readonly property bool pairing: session !== null && !(paired && pairedFolded)
    readonly property var setup: link.setup ?? null
    readonly property bool settingUp: setup !== null && setup.state !== "off"
    readonly property bool empty: page.listed && page.devices.length === 0
    readonly property real cardPad: 28
    property var shownSession: ({})

    function leave(): void {
        if (session !== null)
            page.run("link.cancel", {}, null)
    }
    function pair(): void {
        page.run("link.pair", {}, null)
    }

    onSessionChanged: if (session !== null) shownSession = session
    onPairedChanged: {
        pairedFolded = false
        if (paired)
            pairedHold.restart()
        else
            pairedHold.stop()
    }

    HeldPick { id: setupAsk; inEffect: stage.settingUp }
    Timer {
        id: pairedHold
        interval: Tokens.pairedHoldMs
        onTriggered: stage.pairedFolded = true
    }

    Group {
        width: stage.width

        Item {
            width: stage.width
            height: stage.pairing ? card.implicitHeight + 2 * stage.cardPad : stage.empty ? nothing.implicitHeight : devices.implicitHeight

            BlurFade {
                anchors.fill: parent
                current: !stage.pairing && stage.empty
                EmptyState {
                    id: nothing
                    glyph: Tokens.glyphPhones
                    heading: "Connect your phone or tablet"
                    text: "Send files and links, use it as a camera, or control it with this keyboard and pointer."
                    actions: Button {
                        objectName: "link.pair.first"
                        kind: "primary"
                        text: "Pair a Phone or Tablet"
                        onClicked: stage.pair()
                    }
                }
            }
            BlurFade {
                anchors.fill: parent
                current: !stage.pairing && !stage.empty
                DeviceStage {
                    id: devices
                    width: stage.width
                    height: implicitHeight
                    devices: stage.page.devices
                    chosen: stage.page.chosen?.key ?? ""
                    onChose: key => stage.page.pick(key)
                    onPairAsked: stage.pair()
                }
            }
            BlurFade {
                anchors.fill: parent
                current: stage.pairing
                PhonePairing {
                    id: card
                    x: stage.cardPad
                    y: stage.cardPad
                    width: stage.width - 2 * stage.cardPad
                    pairing: stage.shownSession
                    setup: stage.setup
                    settingUp: stage.settingUp
                    askedForSetup: setupAsk.holding
                    onAnswered: accept => stage.page.run("link.answer", { accept: accept }, null)
                    onCancelled: stage.page.run("link.cancel", {}, null)
                    onNewCode: stage.pair()
                    onSetupWanted: setupAsk.choose(true, (wanted, done) => stage.page.run("link.setup", {}, done))
                    onSetupNotWanted: stage.page.run("link.setup_stop", {}, null)
                }
            }
        }
    }
}
