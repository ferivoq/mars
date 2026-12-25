pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property AccessoryState bose
    signal opened(string name)

    readonly property var mode: bose.control("mode")
    readonly property var anr: bose.control("anr")
    readonly property var cncLevel: bose.control("cnc_level")
    readonly property var selfVoice: bose.control("self_voice")
    readonly property var shortcut: bose.control("shortcut")
    readonly property var language: bose.control("language")
    readonly property var autoOff: bose.control("auto_off")
    readonly property var status: bose.ready ? (bose.held.status ?? []) : []
    readonly property bool hasBands: words.bands.some(band => main.bose.control(band.control) !== null)

    spacing: Kit.tokens.groupGap

    BoseWords { id: words }

    AccessoryHeader { accessory: main.bose }

    AccessorySection {
        heading: "Noise"
        visible: !!main.mode || !!main.anr || main.cncLevel !== null || main.bose.reports(words.noise)
        AccessoryDiscs {
            accessory: main.bose
            control: "mode"
            choice: main.mode
            glyphs: ({ quiet: Kit.tokens.glyphHearingOff, aware: Kit.tokens.glyphHearing, other: Kit.tokens.glyphMore })
            otherwise: Kit.tokens.glyphAutoFix
        }
        AccessoryDiscs {
            accessory: main.bose
            control: "anr"
            choice: main.anr
            glyphs: ({ off: Kit.tokens.glyphHearing, other: Kit.tokens.glyphMore })
            otherwise: Kit.tokens.glyphHearingOff
        }
        AccessorySwitches {
            accessory: main.bose
            rows: words.noise
        }
        AccessoryLevel {
            accessory: main.bose
            control: "cnc_level"
            level: main.cncLevel
            title: "Noise cancellation level"
            ends: ["Lower", "Higher"]
        }
    }

    AccessorySection {
        heading: "Sound"
        visible: main.hasBands || !!main.selfVoice
        Repeater {
            model: words.bands
            AccessoryLevel {
                required property var modelData
                accessory: main.bose
                control: modelData.control
                level: main.bose.control(modelData.control)
                title: modelData.title
                ends: ["−", "+"]
                middle: "0"
            }
        }
        SettingsRow {
            objectName: "bose.self_voice"
            visible: !!main.selfVoice
            size: "tall"
            title: "Self voice"
            sub: main.bose.chosenName(main.selfVoice) || "How much of your own voice you hear on calls"
            chevron: true
            clickable: true
            onClicked: main.opened("self_voice")
        }
    }

    AccessorySection {
        heading: "General"
        visible: !!main.shortcut || !!main.language || !!main.autoOff || main.bose.reports(words.general)
        SettingsRow {
            objectName: "bose.shortcut"
            visible: !!main.shortcut
            size: "tall"
            title: main.shortcut ? main.shortcut.name : ""
            sub: main.bose.chosenName(main.shortcut)
            chevron: true
            clickable: true
            onClicked: main.opened("shortcut")
        }
        AccessorySwitches {
            accessory: main.bose
            rows: words.general
        }
        SettingsRow {
            objectName: "bose.language"
            visible: !!main.language
            size: "tall"
            title: "Voice prompt language"
            sub: main.bose.chosenName(main.language)
            chevron: true
            clickable: true
            onClicked: main.opened("language")
        }
        SettingsRow {
            objectName: "bose.auto_off"
            visible: !!main.autoOff
            size: "tall"
            title: "Auto-off"
            sub: main.bose.chosenName(main.autoOff)
            chevron: true
            clickable: true
            onClicked: main.opened("auto_off")
        }
    }

    AccessorySection {
        heading: "Status"
        visible: main.status.length > 0
        Repeater {
            model: main.status
            SettingsRow {
                required property var modelData
                objectName: "bose.status." + modelData.key
                title: modelData.name
                value: modelData.value
            }
        }
    }

    AccessoryAbout { accessory: main.bose }
}
