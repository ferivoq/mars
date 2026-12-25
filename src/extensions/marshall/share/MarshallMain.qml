pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property AccessoryState marshall
    signal opened(string name)

    readonly property var tone: marshall.control("tone")
    readonly property var preset: marshall.control("eq")
    readonly property var slot: marshall.control("eq_slot")
    readonly property var bass: marshall.control("bass")
    readonly property var treble: marshall.control("treble")
    readonly property var placement: marshall.control("placement")
    readonly property var preservation: marshall.control("battery_preservation")
    readonly property bool hasEqualizer: !!preset || !!slot

    spacing: Kit.tokens.groupGap

    MarshallWords { id: words }

    AccessoryHeader { accessory: main.marshall }

    AccessorySection {
        heading: "Sound"
        visible: !!main.tone || main.hasEqualizer || !!main.bass || !!main.treble || main.marshall.reports(words.sound)
        SettingsRow {
            objectName: "marshall.tone"
            visible: !!main.tone
            size: "tall"
            title: "Sound mode"
            sub: main.marshall.chosenName(main.tone)
            chevron: true
            clickable: true
            onClicked: main.opened("tone")
        }
        SettingsRow {
            objectName: "marshall.eq"
            visible: main.hasEqualizer
            size: "tall"
            title: "Equalizer"
            sub: main.marshall.chosenName(main.preset) || main.marshall.chosenName(main.slot)
            chevron: true
            clickable: true
            onClicked: main.opened("eq")
        }
        AccessoryLevel {
            accessory: main.marshall
            control: "bass"
            level: main.bass
            title: "Bass"
            ends: ["Less", "More"]
            reading: "number"
        }
        AccessoryLevel {
            accessory: main.marshall
            control: "treble"
            level: main.treble
            title: "Treble"
            ends: ["Less", "More"]
            reading: "number"
        }
        AccessorySwitches {
            accessory: main.marshall
            rows: words.sound
        }
    }

    MarshallNoise { marshall: main.marshall }

    AccessorySection {
        heading: "System"
        visible: !!main.placement || !!main.preservation || main.marshall.reports(words.system)
        AccessorySwitches {
            accessory: main.marshall
            rows: words.system
        }
        SettingsRow {
            objectName: "marshall.placement"
            visible: !!main.placement
            size: "tall"
            title: "Placement"
            sub: main.marshall.chosenName(main.placement)
            chevron: true
            clickable: true
            onClicked: main.opened("placement")
            below: Component {
                RowNote { text: "Tunes the sound to where the speaker stands" }
            }
        }
        SettingsRow {
            objectName: "marshall.battery_preservation"
            visible: !!main.preservation
            size: "tall"
            title: "Battery preservation"
            sub: main.marshall.chosenName(main.preservation)
            chevron: true
            clickable: true
            onClicked: main.opened("battery_preservation")
            below: Component {
                RowNote { text: "Charges more gently so the battery lasts more years" }
            }
        }
    }

    AccessoryAbout { accessory: main.marshall }
}
