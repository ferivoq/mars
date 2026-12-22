pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property AccessoryState earphones
    signal opened(string name)

    readonly property var equalizer: earphones.control("eq")
    readonly property var find: earphones.control("find")
    readonly property bool ringRefused: earphones.refuses(earphones.ringControl)

    spacing: Kit.tokens.groupGap

    NothingWords { id: words }

    AccessoryHeader { accessory: main.earphones }

    NothingNoise {
        earphones: main.earphones
        onOpened: name => main.opened(name)
    }

    AccessorySection {
        heading: "Sound"
        visible: !!main.equalizer || main.earphones.reports(words.sound)
        SettingsRow {
            objectName: "earphones.eq"
            visible: !!main.equalizer
            size: "tall"
            title: "Equalizer"
            sub: main.earphones.chosenName(main.equalizer)
            chevron: true
            clickable: true
            onClicked: main.opened("eq")
        }
        AccessorySwitches {
            accessory: main.earphones
            rows: words.sound
        }
        AccessoryLevel {
            accessory: main.earphones
            control: "bass_level"
            level: main.earphones.control("bass_level")
            showing: main.earphones.switches.bass === true
            title: "Bass level"
            ends: ["Lighter", "Deeper"]
        }
    }

    AccessorySection {
        heading: "Controls"
        visible: main.earphones.reports(words.controls)
        AccessorySwitches {
            accessory: main.earphones
            rows: words.controls
        }
    }

    AccessoryAbout { accessory: main.earphones }

    Group {
        width: parent.width
        visible: !!main.find && !main.find.each
        SettingsRow {
            objectName: "earphones.find"
            size: "tall"
            lead: Kit.tokens.glyphBellRingOutline
            title: main.earphones.ringing ? "Stop ringing" : "Find my earbuds"
            titleColor: Kit.theme.accent
            sub: main.ringRefused ? main.earphones.trouble(main.earphones.ringControl)
               : main.earphones.ringing ? "Ringing" : "Plays a loud sound on the earbuds"
            subTone: main.ringRefused ? "danger" : main.earphones.ringing ? "attention" : ""
            clickable: true
            onClicked: main.earphones.ring(!main.earphones.ringing)
        }
    }

    Group {
        width: parent.width
        visible: !!main.find && !!main.find.each
        Repeater {
            model: words.sides
            SettingsRow {
                id: side
                required property var modelData
                readonly property bool ringing: !!main.find && !!main.find[modelData.key]
                readonly property bool refused: main.earphones.refuses(modelData.control)
                objectName: "earphones.find." + modelData.key
                size: "tall"
                lead: Kit.tokens.glyphBellRingOutline
                title: side.ringing ? "Stop ringing" : modelData.title
                titleColor: Kit.theme.accent
                sub: side.refused ? main.earphones.trouble(modelData.control)
                   : side.ringing ? "Ringing" : "Plays a loud sound on this earbud"
                subTone: side.refused ? "danger" : side.ringing ? "attention" : ""
                clickable: true
                onClicked: main.earphones.change(modelData.control, !side.ringing, null)
            }
        }
    }
}
