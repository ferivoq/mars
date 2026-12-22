pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

AccessorySection {
    id: section

    required property AccessoryState marshall

    readonly property var noise: marshall.control("noise")

    heading: "Noise"
    visible: !!noise

    AccessoryDiscs {
        id: discs
        accessory: section.marshall
        control: "noise"
        choice: section.noise
        glyphs: ({
            anc: Kit.tokens.glyphHearingOff,
            transparency: Kit.tokens.glyphHearing,
            off: Kit.tokens.glyphEarbuds
        })
    }
    AccessoryLevel {
        accessory: section.marshall
        control: "anc_level"
        level: section.marshall.control("anc_level")
        showing: discs.shown === "anc"
        revealed: true
        title: "Noise cancellation strength"
        ends: ["Weaker", "Stronger"]
        reading: "percent"
    }
    AccessoryLevel {
        accessory: section.marshall
        control: "transparency_level"
        level: section.marshall.control("transparency_level")
        showing: discs.shown === "transparency"
        revealed: true
        title: "Transparency strength"
        ends: ["Weaker", "Stronger"]
        reading: "percent"
    }
}
