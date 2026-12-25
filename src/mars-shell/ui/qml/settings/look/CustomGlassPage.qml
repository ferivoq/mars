pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: custom

    required property var wallpaper
    required property var scene
    required property var glass
    required property var set

    function percent(value: real): string {
        return `${value}%`
    }

    name: "custom"
    title: "Custom glass"

    WindowsDesk {
        width: Math.min(parent.width, Tokens.deskWidth)
        wallpaper: custom.wallpaper
        scene: custom.scene
    }
    Gap {}
    SettingsGroup {
        SliderRow {
            id: focusedRow
            title: "Focused window"
            from: 50
            to: 100
            step: 1
            position: custom.glass.focused ?? 0
            value: custom.percent(focusedRow.snappedValue)
            settle: (value, done) => custom.set({ glass_focused: value }, done)
        }
        SliderRow {
            id: othersRow
            title: "Other windows"
            from: 40
            to: 100
            step: 1
            position: custom.glass.others ?? 0
            value: custom.percent(othersRow.snappedValue)
            settle: (value, done) => custom.set({ glass_others: value }, done)
        }
        SliderRow {
            id: blurRow
            title: "Blur"
            from: 0
            to: 100
            step: 1
            position: custom.glass.blur ?? 0
            value: blurRow.snappedValue > 0 ? custom.percent(blurRow.snappedValue) : "Off"
            settle: (value, done) => custom.set({ glass_blur: value }, done)
        }
        SliderRow {
            id: darkenRow
            title: "Darken behind"
            from: 0
            to: 60
            step: 1
            position: custom.glass.darken ?? 0
            value: custom.percent(darkenRow.snappedValue)
            settle: (value, done) => custom.set({ glass_darken: value }, done)
        }
        SliderRow {
            id: bendRow
            visible: !!custom.glass.bend_installed
            title: "Bend at edges"
            from: 0
            to: 100
            step: 1
            position: custom.glass.bend ?? 0
            value: custom.percent(bendRow.snappedValue)
            settle: (value, done) => custom.set({ glass_bend: value }, done)
        }
        SettingsRow {
            title: "Light on edges"
            trail: Component {
                Switch {
                    checked: !!custom.glass.rim
                    act: (on, done) => custom.set({ glass_rim: on }, done)
                }
            }
        }
    }
    PageNote { text: "The desk above shows each change once you let go." }
}
