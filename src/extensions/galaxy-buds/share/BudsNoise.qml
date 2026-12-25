pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

AccessorySection {
    id: section

    required property AccessoryState buds
    required property var switchRows

    readonly property var noise: buds.control("noise")

    heading: "Noise"
    visible: !!noise || buds.reports(switchRows)

    AccessoryDiscs {
        id: discs
        accessory: section.buds
        control: "noise"
        choice: section.noise
        glyphs: ({
            off: Kit.tokens.glyphEarbuds,
            anc: Kit.tokens.glyphHearingOff,
            ambient: Kit.tokens.glyphHearing,
            adaptive: Kit.tokens.glyphAutoFix,
            other: Kit.tokens.glyphMore
        })
    }
    AccessoryLevel {
        accessory: section.buds
        control: "ambient_level"
        level: section.buds.control("ambient_level")
        showing: discs.shown === "ambient"
        revealed: true
        title: "Ambient level"
        ends: ["Quieter", "Louder"]
    }
    AccessoryLevel {
        accessory: section.buds
        control: "anc_level"
        level: section.buds.control("anc_level")
        showing: discs.shown === "anc"
        revealed: true
        title: "Noise canceling level"
        ends: ["Lower", "Higher"]
    }
    AccessorySwitches {
        accessory: section.buds
        rows: section.switchRows
    }
}
