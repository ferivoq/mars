pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property AccessoryState soundcore
    signal opened(string name)

    readonly property var equalizer: soundcore.control("eq")

    spacing: Kit.tokens.groupGap

    SoundcoreWords { id: words }

    AccessoryHeader { accessory: main.soundcore }

    SoundcoreNoise {
        soundcore: main.soundcore
        switchRows: words.noise
        onOpened: name => main.opened(name)
    }

    AccessorySection {
        heading: "Sound"
        visible: !!main.equalizer
        SettingsRow {
            objectName: "soundcore.eq"
            size: "tall"
            title: "Equalizer"
            sub: main.soundcore.chosenName(main.equalizer)
            chevron: true
            clickable: true
            onClicked: main.opened("eq")
        }
    }

    AccessorySection {
        heading: "Controls"
        visible: main.soundcore.reports(words.controls)
        AccessorySwitches {
            accessory: main.soundcore
            rows: words.controls
        }
    }

    AccessoryAbout { accessory: main.soundcore }
}
