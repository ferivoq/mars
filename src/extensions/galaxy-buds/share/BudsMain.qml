pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property AccessoryState buds
    signal opened(string name)

    readonly property var equalizer: buds.control("eq")
    readonly property var touchHold: buds.control("touch_hold")
    readonly property string holdLeft: buds.chosenName(touchHold?.left)
    readonly property string holdRight: buds.chosenName(touchHold?.right)
    readonly property string holdNames: holdLeft === holdRight ? holdLeft
                                      : [holdLeft, holdRight].filter(name => name !== "").join(" · ")
    readonly property var balance: buds.control("balance")
    readonly property bool ringRefused: buds.refuses(buds.ringControl)

    spacing: Kit.tokens.groupGap

    BudsWords { id: words }

    AccessoryHeader { accessory: main.buds }

    BudsNoise {
        buds: main.buds
        switchRows: words.noise
    }

    AccessorySection {
        heading: "Sound"
        visible: !!main.equalizer || main.balance !== null || main.buds.reports(words.sound)
        SettingsRow {
            objectName: "buds.eq"
            visible: !!main.equalizer
            size: "tall"
            title: "Equalizer"
            sub: main.buds.chosenName(main.equalizer)
            chevron: true
            clickable: true
            onClicked: main.opened("eq")
        }
        AccessorySwitches {
            accessory: main.buds
            rows: words.sound
        }
        AccessoryLevel {
            accessory: main.buds
            control: "balance"
            level: main.balance
            title: "Left/right sound balance"
            ends: ["Left", "Right"]
            middle: "Center"
        }
    }

    AccessorySection {
        heading: "Controls"
        visible: !!main.touchHold || main.buds.reports(words.controls)
        SettingsRow {
            objectName: "buds.touch_hold"
            visible: !!main.touchHold
            size: "tall"
            title: "Touch and hold"
            sub: main.holdNames
            chevron: true
            clickable: true
            onClicked: main.opened("touch_hold")
        }
        AccessorySwitches {
            accessory: main.buds
            rows: words.controls
        }
    }

    AccessorySection {
        heading: "Advanced"
        visible: main.buds.reports(words.advanced)
        AccessorySwitches {
            accessory: main.buds
            rows: words.advanced
        }
    }

    AccessoryAbout { accessory: main.buds }

    Group {
        width: parent.width
        visible: main.buds.ready
        SettingsRow {
            objectName: "buds.find"
            size: "tall"
            lead: Kit.tokens.glyphBellRingOutline
            title: main.buds.ringing ? "Stop ringing" : "Find my earbuds"
            titleColor: Kit.theme.accent
            sub: main.ringRefused ? main.buds.trouble(main.buds.ringControl)
               : main.buds.ringing ? "Ringing" : "Plays a loud sound on both earbuds"
            subTone: main.ringRefused ? "danger" : main.buds.ringing ? "attention" : ""
            clickable: true
            onClicked: main.buds.ring(!main.buds.ringing)
        }
    }
}
