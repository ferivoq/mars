pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

AccessorySection {
    id: section

    required property AccessoryState earbuds
    signal opened(string key)

    readonly property var noise: earbuds.control("noise")
    readonly property var menus: earbuds.control("menus") ?? ({})
    readonly property var levels: [
        { key: "anc_level", mode: "anc", title: "Noise canceling level" },
        { key: "awareness_level", mode: "awareness", title: "Awareness" }
    ]

    heading: "Noise"
    visible: !!noise

    AccessoryDiscs {
        id: discs
        accessory: section.earbuds
        control: "noise"
        choice: section.noise
        glyphs: ({
            off: Kit.tokens.glyphEarbuds,
            anc: Kit.tokens.glyphHearingOff,
            awareness: Kit.tokens.glyphHearing,
            other: Kit.tokens.glyphMore
        })
    }

    Repeater {
        model: section.levels
        SettingsRow {
            required property var modelData
            readonly property var menu: section.menus[modelData.key] ?? null
            readonly property string trouble: section.earbuds.trouble(modelData.key)
            objectName: "huawei." + modelData.key
            visible: !!menu && discs.shown === modelData.mode
            size: "tall"
            title: modelData.title
            sub: trouble !== "" ? trouble : section.earbuds.chosenName(menu?.parts[0])
            subTone: trouble !== "" ? "danger" : ""
            chevron: true
            clickable: true
            onClicked: section.opened(modelData.key)
        }
    }
}
