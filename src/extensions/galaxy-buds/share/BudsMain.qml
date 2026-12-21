pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property BudsState buds
    signal opened(string name)

    readonly property var equalizer: buds.equalizer
    readonly property var touchHold: buds.touchHold
    readonly property string equalizerName: equalizer ? nameOf(equalizer.presets, equalizer.preset) : ""
    readonly property string holdLeft: touchHold ? nameOf(touchHold.options.left, touchHold.left) : ""
    readonly property string holdRight: touchHold ? nameOf(touchHold.options.right, touchHold.right) : ""
    readonly property string holdNames: holdLeft === holdRight ? holdLeft
                                      : [holdLeft, holdRight].filter(name => name !== "").join(" · ")
    readonly property bool ringRefused: buds.refuses("ring")

    function nameOf(options: var, key: var): string {
        return options.find(option => option.key === key)?.name ?? ""
    }

    spacing: Kit.tokens.groupGap

    BudsWords { id: words }

    DevicePicture {
        anchors.horizontalCenter: parent.horizontalCenter
        visible: main.buds.picture !== ""
        picture: main.buds.picture
    }

    BudsBattery {
        anchors.horizontalCenter: parent.horizontalCenter
        levels: main.buds.battery
        charging: main.buds.charging
    }

    EmptyState {
        visible: main.buds.notice !== ""
        tone: main.buds.unreachable ? "danger" : "empty"
        text: main.buds.notice
        actions: [
            Button {
                objectName: "buds.retry"
                visible: main.buds.unreachable
                enabled: !main.buds.retrying
                text: "Try Again"
                onClicked: main.buds.retry()
            }
        ]
    }

    BudsNoise {
        buds: main.buds
        switchRows: words.noise
    }

    BudsSection {
        heading: "Sound"
        visible: !!main.equalizer || main.buds.balance !== null || main.buds.reports(words.sound)
        SettingsRow {
            objectName: "buds.eq"
            visible: !!main.equalizer
            size: "tall"
            title: "Equalizer"
            sub: main.equalizerName
            chevron: true
            clickable: true
            onClicked: main.opened("eq")
        }
        BudsSwitches {
            buds: main.buds
            rows: words.sound
        }
        BudsLevel {
            buds: main.buds
            control: "balance"
            level: main.buds.balance
            title: "Left/right sound balance"
            ends: ["Left", "Right"]
            middle: "Center"
        }
    }

    BudsSection {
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
        BudsSwitches {
            buds: main.buds
            rows: words.controls
        }
    }

    BudsSection {
        heading: "Advanced"
        visible: main.buds.reports(words.advanced)
        BudsSwitches {
            buds: main.buds
            rows: words.advanced
        }
    }

    BudsSection {
        heading: "About"
        visible: main.buds.about.length > 0
        Repeater {
            model: main.buds.about
            SettingsRow {
                required property var modelData
                objectName: "buds.about." + modelData.key
                title: modelData.name
                value: modelData.value
            }
        }
    }

    Group {
        width: parent.width
        visible: main.buds.ready
        SettingsRow {
            objectName: "buds.find"
            size: "tall"
            lead: Kit.tokens.glyphBellRingOutline
            title: main.buds.ringing ? "Stop ringing" : "Find my earbuds"
            titleColor: Kit.theme.accent
            sub: main.ringRefused ? main.buds.trouble("ring")
               : main.buds.ringing ? "Ringing" : "Plays a loud sound on both earbuds"
            subTone: main.ringRefused ? "danger" : main.buds.ringing ? "attention" : ""
            clickable: true
            onClicked: main.buds.ring(!main.buds.ringing)
        }
    }
}
