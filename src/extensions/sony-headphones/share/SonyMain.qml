pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property AccessoryState sony
    signal opened(string name)

    readonly property var equalizer: sony.control("eq")
    readonly property var autoOff: sony.control("auto_power_off")
    readonly property var guidanceVolume: sony.control("voice_guidance_volume")

    spacing: Kit.tokens.groupGap

    SonyWords { id: words }

    AccessoryHeader { accessory: main.sony }

    SonyNoise {
        sony: main.sony
        onOpened: name => main.opened(name)
    }

    AccessorySection {
        heading: "Sound"
        visible: !!main.equalizer || main.sony.reports(words.sound)
        SettingsRow {
            objectName: "sony.eq"
            visible: !!main.equalizer
            size: "tall"
            title: "Equalizer"
            sub: main.sony.chosenName(main.equalizer)
            chevron: true
            clickable: true
            onClicked: main.opened("eq")
        }
        AccessorySwitches {
            accessory: main.sony
            rows: words.sound
        }
    }

    AccessorySection {
        heading: "Controls"
        visible: main.sony.reports(words.controls)
        AccessorySwitches {
            accessory: main.sony
            rows: words.controls
        }
    }

    AccessorySection {
        heading: "System"
        visible: !!main.autoOff || !!main.guidanceVolume || main.sony.reports(words.system)
        AccessorySwitches {
            accessory: main.sony
            rows: words.system
        }
        AccessoryLevel {
            accessory: main.sony
            control: "voice_guidance_volume"
            level: main.guidanceVolume
            showing: main.sony.switches.voice_guidance !== false
            title: "Voice guidance volume"
            ends: ["Quieter", "Louder"]
            middle: "Normal"
        }
        SettingsRow {
            objectName: "sony.auto_power_off"
            visible: !!main.autoOff
            size: "tall"
            title: "Turn off automatically"
            sub: main.sony.chosenName(main.autoOff)
            chevron: true
            clickable: true
            onClicked: main.opened("auto_power_off")
        }
    }

    AccessoryAbout { accessory: main.sony }
}
