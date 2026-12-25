pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    required property SettingsPage page
    required property var offer
    property bool added: false
    readonly property var inUse: inputTopic.data.layouts ?? null
    readonly property bool typedAlready: (inUse ?? []).some(used => offer.layouts.some(typing => typing.layout === used.layout && typing.variant === used.variant))
    readonly property string switchKeys: KeyboardWords.switchName(inputTopic.data.switch_with ?? "")
    signal declined()
    onOfferChanged: added = false

    readonly property bool wanted: added || (inUse !== null && inUse.length < KeyboardWords.mostLayouts && !typedAlready)
    title: added ? `${offer.language} keyboard added` : `Type in ${offer.language} too?`
    sub: added && switchKeys !== "" ? `Switch with ${switchKeys}` : ""
    trail: added ? null : buttons

    function add(): void {
        const best = offer.layouts[0]
        const layouts = inUse.map(used => ({ layout: used.layout, variant: used.variant }))
        sending.run("keyboard", landed => page.run("input.set", { layouts: layouts.concat([{ layout: best.layout, variant: best.variant }]) }, (ok, reply) => {
            if (ok)
                row.added = true
            landed(ok, reply)
        }))
    }

    Topic { id: inputTopic; name: "input" }
    InFlight { id: sending }
    Component {
        id: buttons
        Row {
            spacing: Tokens.controlGap
            enabled: !sending.running
            Button {
                filled: true
                text: "Not Now"
                onClicked: row.declined()
            }
            Button {
                filled: true
                text: "Add Keyboard"
                onClicked: row.add()
            }
        }
    }
}
