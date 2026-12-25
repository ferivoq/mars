pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: card

    required property var pairing
    required property var setup
    required property bool settingUp
    property bool askedForSetup: false
    property real now: Date.now() / 1000
    readonly property var asking: pairing.asking ?? null
    readonly property string ended: pairing.ended ?? ""
    readonly property bool appArrived: settingUp && (setup.downloads ?? 0) > 0
    readonly property bool gettingApp: (settingUp || askedForSetup) && !appArrived && asking === null && ended === ""
    readonly property bool phoneJoined: gettingApp && (setup?.phones ?? 0) > 0
    readonly property string face: asking !== null ? "device" : gettingApp ? "wifi" : "code"
    readonly property string mode: ended !== "" ? ended
                                 : asking !== null ? (asking.answered ? "pairing" : "confirm")
                                 : gettingApp ? (phoneJoined ? "joined" : "join")
                                 : (pairing.rows ?? []).length === 0 ? "opening"
                                 : "code"
    readonly property int secondsLeft: Math.max(0, Math.round((pairing.closes_at ?? 0) - now))
    readonly property string countdown: Format.clock(secondsLeft)
    readonly property string name: asking?.name ?? ""
    readonly property string about: asking && asking.model ? `${asking.model}. ` : ""
    readonly property string codeLife: (pairing.closes_at ?? 0) > 0 ? ` This code works for ${countdown}.` : ""
    readonly property int downloaded: setup && setup.total > 0 ? Math.round(100 * setup.sent / setup.total) : 0

    signal answered(bool accept)
    signal cancelled()
    signal newCode()
    signal setupWanted()
    signal setupNotWanted()

    implicitHeight: body.height

    Timer {
        interval: Tokens.countdownTickMs
        repeat: true
        triggeredOnStart: true
        running: card.visible && (card.pairing.closes_at ?? 0) > 0 && card.ended === ""
        onTriggered: card.now = Date.now() / 1000
    }

    Item {
        id: body
        width: card.width
        height: Math.max(stage.height, copy.height + Tokens.askSide + buttons.height)

        Item {
            id: stage
            width: Tokens.pairStage
            height: Tokens.pairStage

            BlurFade {
                anchors.fill: parent
                current: card.face === "code"
                QrTile {
                    anchors.centerIn: parent
                    paper: true
                    box: Tokens.pairStage
                    rows: card.pairing.rows ?? []
                    over: card.ended === "expired" ? "Expired" : ""
                    overGlyph: Tokens.glyphClose
                }
            }
            BlurFade {
                anchors.fill: parent
                current: card.face === "wifi"
                QrTile {
                    anchors.centerIn: parent
                    paper: true
                    box: Tokens.pairStage
                    rows: card.setup?.rows ?? []
                    over: card.phoneJoined ? "A phone joined" : ""
                    overGlyph: Tokens.glyphCheck
                }
            }
            BlurFade {
                anchors.fill: parent
                current: card.face === "device"
                DevicePortrait {
                    anchors.fill: parent
                    screen: card.asking?.screen ?? null
                    mark: card.mode === "pairing" ? "busy" : card.mode === "paired" ? "done"
                        : card.mode === "declined" || card.mode === "failed" ? card.mode : ""
                }
            }
        }

        Column {
            id: copy
            x: stage.width + Tokens.askStepsIndent
            width: body.width - x
            spacing: Tokens.pairCopyGap

            Txt {
                width: parent.width
                visible: text !== ""
                role: "accent"
                text: card.gettingApp ? "Step 1 of 2: Get the app"
                    : card.appArrived && card.mode === "code" ? "Step 2 of 2: Pair" : ""
            }
            Txt {
                objectName: "link.pairing.title"
                width: parent.width
                role: "title"
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                maximumLineCount: 3
                elide: Text.ElideRight
                text: ({
                    opening: "Making a code…",
                    code: card.appArrived ? "Now scan this code" : "Scan this code with your phone or tablet",
                    join: "Scan this code to get Mars Link",
                    joined: "Install Mars Link from the page on your phone",
                    confirm: `Pair with ${card.name}?`,
                    pairing: `Pairing with ${card.name}…`,
                    paired: `${card.name} is paired`,
                    declined: "Not paired",
                    expired: "This code has expired",
                    failed: `Couldn’t pair with ${card.name}`
                })[card.mode] ?? ""
            }
            InsetCard {
                visible: card.mode === "join" && (card.setup?.ssid ?? "") !== ""
                Grid {
                    columns: 2
                    columnSpacing: Tokens.gap
                    Txt { role: "sub"; text: "Network" }
                    Txt { text: card.setup?.ssid ?? "" }
                    Txt { role: "sub"; text: "Password" }
                    Txt { mono: true; text: card.setup?.password ?? "" }
                }
            }
            Txt {
                width: parent.width
                visible: text !== ""
                role: "sub"
                wrapMode: Text.Wrap
                text: ({
                    opening: "This can take a few seconds.",
                    code: (card.appArrived ? "Open Mars Link on your phone and tap Pair with a laptop." : "Use its camera, or tap Pair with a laptop in the Mars Link app.") + card.codeLife,
                    join: card.setup?.state === "starting" ? (card.setup.detail || "Starting the network…")
                        : "Your phone joins a temporary Wi-Fi network from this laptop. Then the download page opens.",
                    joined: `Downloading: ${card.downloaded}%. The pairing code shows here next.`,
                    confirm: `${card.about}Only pair a device you recognise.`,
                    pairing: "Keep it near this laptop.",
                    paired: "It’s ready to use.",
                    declined: `${card.name} can scan a new code to try again.`,
                    expired: "Codes work for 5 minutes. Get a new one to continue.",
                    failed: "It stopped answering. Keep it on the same Wi-Fi as this laptop, or plug it in, then scan a new code."
                })[card.mode] ?? ""
            }
            LevelBar {
                width: parent.width
                visible: card.mode === "joined"
                color: Theme.accent
                value: card.downloaded / 100
            }
        }

        Item {
            id: buttons
            x: copy.x
            y: body.height - height
            width: copy.width
            height: Math.max(leftButtons.height, rightButtons.height)

            Button {
                id: leftButtons
                objectName: "link.pairing.setup"
                anchors.verticalCenter: parent.verticalCenter
                visible: (card.mode === "code" && !card.appArrived) || card.mode === "join"
                kind: "link"
                text: card.mode === "join" ? "I already have the app" : "Get the app first"
                onClicked: card.mode === "join" ? card.setupNotWanted() : card.setupWanted()
            }
            Row {
                id: rightButtons
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: Tokens.controlGap

                Button {
                    objectName: "link.pairing.cancel"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: card.mode !== "pairing" && card.mode !== "paired"
                    kind: "plain"
                    filled: true
                    text: card.mode === "confirm" ? "Decline" : card.mode === "declined" ? "Done" : "Cancel"
                    onClicked: card.mode === "confirm" ? card.answered(false) : card.cancelled()
                }
                Button {
                    objectName: "link.pairing.pair"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: card.mode === "confirm"
                    kind: "primary"
                    text: "Pair"
                    onClicked: card.answered(true)
                }
                Button {
                    objectName: "link.pairing.again"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: card.mode === "declined" || card.mode === "expired" || card.mode === "failed"
                    kind: "primary"
                    text: "New Code"
                    onClicked: card.newCode()
                }
            }
        }
    }
}
