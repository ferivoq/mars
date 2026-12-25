pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

AccessorySection {
    id: section

    required property AccessoryState sony
    signal opened(string name)

    readonly property var noise: sony.control("noise")
    readonly property var sensitivity: sony.control("speak_to_chat_sensitivity")
    readonly property var timeout: sony.control("speak_to_chat_timeout")
    readonly property bool tunable: !!sensitivity || !!timeout

    heading: "Noise"
    visible: !!noise || tunable || sony.reports(words.ambient) || sony.reports(words.speech)

    SonyWords { id: words }

    AccessoryDiscs {
        id: discs
        accessory: section.sony
        control: "noise"
        choice: section.noise
        glyphs: ({
            off: Kit.tokens.glyphEarbuds,
            anc: Kit.tokens.glyphHearingOff,
            wind: Kit.tokens.glyphFilter,
            ambient: Kit.tokens.glyphHearing
        })
    }
    AccessoryLevel {
        accessory: section.sony
        control: "ambient_level"
        level: section.sony.control("ambient_level")
        showing: discs.shown === "ambient"
        revealed: true
        title: "Ambient sound level"
        ends: ["Quieter", "Louder"]
    }
    AccessorySwitches {
        accessory: section.sony
        rows: discs.shown === "ambient" ? words.ambient : []
    }
    AccessorySwitches {
        accessory: section.sony
        rows: words.speech
    }
    SettingsRow {
        objectName: "sony.speak_to_chat_options"
        visible: section.tunable && section.sony.switches.speak_to_chat !== false
        title: "Speak-to-Chat options"
        chevron: true
        clickable: true
        onClicked: section.opened("speak_to_chat")
    }
}
