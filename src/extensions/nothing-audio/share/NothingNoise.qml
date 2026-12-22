pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

AccessorySection {
    id: section

    required property AccessoryState earphones
    signal opened(string name)

    readonly property var noise: earphones.control("noise")
    readonly property var strength: earphones.control("anc_strength")

    heading: "Noise control"
    visible: !!noise

    AccessoryDiscs {
        id: discs
        accessory: section.earphones
        control: "noise"
        choice: section.noise
        glyphs: ({
            off: Kit.tokens.glyphEarbuds,
            anc: Kit.tokens.glyphHearingOff,
            ambient: Kit.tokens.glyphHearing
        })
    }
    SettingsRow {
        objectName: "earphones.anc_strength"
        visible: !!section.strength && discs.shown === "anc"
        size: "tall"
        title: "Noise cancellation strength"
        sub: section.earphones.chosenName(section.strength)
        chevron: true
        clickable: true
        onClicked: section.opened("anc_strength")
    }
}
