pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: page

    required property var device

    readonly property string drawnModel: "sony-dualsense-wireless-controller-ps5"
    readonly property bool lightDrawn: device.product?.id === drawnModel
    readonly property var player: pad.control("player")
    readonly property var playerBrightness: pad.control("player_brightness")
    readonly property var vibration: pad.control("vibration")
    readonly property var turnOff: pad.control("turn_off")
    readonly property string usedBy: pad.held?.used_by ?? ""
    readonly property bool batteryAlarm: !!device.critical && !device.charging

    width: parent ? parent.width : implicitWidth
    spacing: Kit.tokens.groupGap

    function lightsOf(key: string): var {
        switch (key) {
        case "1": return [false, false, true, false, false]
        case "2": return [false, true, false, true, false]
        case "3": return [true, false, true, false, true]
        case "4": return [true, true, false, true, true]
        default: return [false, false, false, false, false]
        }
    }
    function playerChoices(): var {
        return (player?.options ?? []).map(option => ({
            key: option.key,
            name: option.name,
            drawn: option.key !== "off",
            lights: lightsOf(option.key)
        }))
    }

    Extension { id: ext }

    AccessoryState {
        id: pad
        device: page.device
        extension: ext
        topicName: "controllers"
        objectPrefix: "playstation"
        noun: "controller"
    }

    AccessoryHeader {
        accessory: pad
        pictureSize: page.lightDrawn ? 230 : Kit.tokens.devicePicture
        pictureRoom: page.lightDrawn ? 150 : pictureSize
        over: page.lightDrawn && pad.ready ? light : null
    }
    Component {
        id: light
        ControllerLight {
            colour: lightRows.shownRgb
            brightness: lightRows.shownBrightness
            lights: page.lightsOf(players.shown)
        }
    }

    Txt {
        x: Kit.tokens.pad
        width: parent.width - 2 * Kit.tokens.pad
        visible: text !== "" && pad.ready
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        role: page.usedBy !== "" ? "" : "danger"
        text: page.usedBy !== "" ? `${page.usedBy} is using the controller. Your settings come back when it closes.`
            : page.batteryAlarm ? "Battery is very low. Charge the controller soon." : ""
    }

    Item {
        width: parent.width
        height: settings.implicitHeight
        visible: pad.ready

        Column {
            id: settings
            width: parent.width
            spacing: Kit.tokens.groupGap
            opacity: page.usedBy === "" ? 1 : 0.45
            layer.enabled: opacity < 1
            Behavior on opacity { NumberAnimation { duration: Kit.tokens.stateMs } }

            LightRows {
                id: lightRows
                pad: pad
            }

            Group {
                width: parent.width
                SettingsRow {
                    title: "Player lights"
                    size: "short"
                    value: pad.chosenName({ chosen: players.shown, options: page.player?.options ?? [] })
                    sub: pad.trouble("player")
                    subTone: "danger"
                    below: Component {
                        Segmented {
                            objectName: "playstation.player"
                            choices: page.playerChoices()
                            chosen: players.shown
                            face: Component { PlayerMark {} }
                            onPicked: key => players.choose(key, (asked, done) => pad.change("player", asked, done))
                        }
                    }
                }
                SettingsRow {
                    title: "Player light brightness"
                    size: "short"
                    sub: pad.trouble("player_brightness")
                    subTone: "danger"
                    below: Component {
                        Segmented {
                            objectName: "playstation.player_brightness"
                            choices: page.playerBrightness?.options ?? []
                            chosen: page.playerBrightness?.chosen ?? null
                            act: (asked, done) => pad.change("player_brightness", asked, done)
                        }
                    }
                }
            }

            Group {
                width: parent.width
                AccessoryLevel {
                    accessory: pad
                    control: "vibration"
                    level: page.vibration
                    title: "Vibration"
                    ends: ["Weakest", "Strongest"]
                }
                SettingsRow {
                    title: "Turn off when idle"
                    size: "short"
                    sub: pad.trouble("turn_off")
                    subTone: "danger"
                    below: Component {
                        Segmented {
                            objectName: "playstation.turn_off"
                            choices: page.turnOff?.options ?? []
                            chosen: page.turnOff?.chosen ?? null
                            act: (asked, done) => pad.change("turn_off", asked, done)
                        }
                    }
                }
            }
        }

        MouseArea {
            anchors.fill: parent
            enabled: page.usedBy !== ""
            hoverEnabled: enabled
            preventStealing: false
        }
    }

    HeldPick {
        id: players
        oneAtATime: true
        inEffect: page.player?.chosen ?? ""
    }
}
