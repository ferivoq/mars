pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

BudsSection {
    id: section

    required property BudsState buds
    required property var switchRows

    readonly property var noise: buds.noise
    readonly property var modeGlyphs: ({
        off: Kit.tokens.glyphEarbuds,
        anc: Kit.tokens.glyphHearingOff,
        ambient: Kit.tokens.glyphHearing,
        adaptive: Kit.tokens.glyphAutoFix,
        other: Kit.tokens.glyphMore
    })
    readonly property var modes: noise ? noise.modes.map(mode => ({ key: mode.key, name: mode.name, glyph: section.modeGlyphs[mode.key] ?? "" })) : []

    heading: "Noise"
    visible: !!noise || buds.reports(switchRows)

    HeldPick {
        id: pick
        oneAtATime: true
        inEffect: section.noise ? section.noise.mode : null
    }

    Column {
        width: parent.width
        visible: !!section.noise
        topPadding: Kit.tokens.cardPad
        bottomPadding: Kit.tokens.cardPad
        spacing: Kit.tokens.gap
        RoundChoices {
            objectName: "buds.noise"
            x: Kit.tokens.pad
            width: parent.width - 2 * Kit.tokens.pad
            choices: section.modes
            chosen: pick.shown
            onPicked: key => pick.choose(key, (mode, done) => section.buds.change("noise", mode, done))
        }
        Txt {
            x: Kit.tokens.pad
            width: parent.width - 2 * Kit.tokens.pad
            visible: text !== ""
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            role: "danger"
            text: section.buds.trouble("noise")
        }
    }
    BudsLevel {
        buds: section.buds
        control: "ambient_level"
        level: section.buds.ambientLevel
        showing: pick.shown === "ambient"
        revealed: true
        title: "Ambient level"
        ends: ["Quieter", "Louder"]
    }
    BudsLevel {
        buds: section.buds
        control: "anc_level"
        level: section.buds.ancLevel
        showing: pick.shown === "anc"
        revealed: true
        title: "Noise canceling level"
        ends: ["Lower", "Higher"]
    }
    BudsSwitches {
        buds: section.buds
        rows: section.switchRows
    }
}
