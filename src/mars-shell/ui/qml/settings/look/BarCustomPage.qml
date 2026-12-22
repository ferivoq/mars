pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: custom

    required property var glass
    required property bool bendInstalled
    required property var setGlass

    function percent(value: real): string {
        return `${value}%`
    }

    name: "custom"
    title: "Custom material"

    SettingsGroup {
        SliderRow {
            id: groundRow
            title: "Opacity"
            from: custom.glass.least_ground ?? 10
            to: 100
            step: 1
            position: custom.glass.ground ?? 0
            value: custom.percent(groundRow.snappedValue)
            settle: (value, done) => custom.setGlass({ panel_ground: value }, done)
        }
        SliderRow {
            id: darkenRow
            visible: custom.bendInstalled
            title: "Darken behind"
            from: 0
            to: 60
            step: 1
            position: custom.glass.darken ?? 0
            value: custom.percent(darkenRow.snappedValue)
            settle: (value, done) => custom.setGlass({ panel_darken: value }, done)
        }
        SliderRow {
            id: bendRow
            visible: custom.bendInstalled
            title: "Bend at edges"
            from: 0
            to: 100
            step: 1
            position: custom.glass.bend ?? 0
            value: custom.percent(bendRow.snappedValue)
            settle: (value, done) => custom.setGlass({ panel_bend: value }, done)
        }
        SettingsRow {
            title: "Light on edges"
            trail: Component {
                Switch {
                    checked: !!custom.glass.rim
                    act: (on, done) => custom.setGlass({ panel_rim: on }, done)
                }
            }
        }
    }
}
