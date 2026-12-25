pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

AccessorySection {
    id: section

    required property AccessoryState soundcore
    required property var switchRows
    signal opened(string name)

    readonly property var noise: soundcore.control("noise")
    readonly property var scene: soundcore.control("anc_scene")

    heading: "Noise"
    visible: !!noise

    AccessoryDiscs {
        id: discs
        accessory: section.soundcore
        control: "noise"
        choice: section.noise
        glyphs: ({
            anc: Kit.tokens.glyphHearingOff,
            transparency: Kit.tokens.glyphHearing,
            normal: Kit.tokens.glyphEarbuds,
            other: Kit.tokens.glyphMore
        })
    }
    AccessoryLevel {
        accessory: section.soundcore
        control: "anc_level"
        level: section.soundcore.control("anc_level")
        showing: discs.shown === "anc"
        revealed: true
        title: "Noise cancellation strength"
        ends: ["Weaker", "Stronger"]
    }
    SettingsRow {
        objectName: "soundcore.anc_scene"
        visible: !!section.scene
        size: "tall"
        title: "Noise cancellation mode"
        sub: section.soundcore.chosenName(section.scene)
        chevron: true
        clickable: true
        onClicked: section.opened("anc_scene")
    }
    AccessorySwitches {
        accessory: section.soundcore
        rows: section.switchRows
    }
}
