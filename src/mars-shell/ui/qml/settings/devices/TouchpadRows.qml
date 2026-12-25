pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: rows

    required property KeyboardPage page
    readonly property var input: page.input
    readonly property real defaultScrollSpeed: input.scroll_speed_default ?? 1

    width: parent ? parent.width : implicitWidth

    Header { text: "Touchpad" }
    SettingsGroup {
        SliderRow {
            id: speedRow
            title: "Speed"
            from: -1
            to: 1
            step: 0.05
            position: rows.input.touchpad_sensitivity ?? rows.page.defaultSensitivity
            value: rows.page.fromDefault(speedRow.snappedValue)
            settle: (value, done) => rows.page.set({ touchpad_sensitivity: value }, done)
        }
        SettingsRow {
            title: "Tap to click"
            sub: rows.input.tap_to_click ?? true ? "Tap with two fingers to right-click" : "Press the touchpad down to click"
            trail: Component {
                Switch {
                    checked: rows.input.tap_to_click ?? true
                    act: (on, done) => rows.page.set({ tap_to_click: on }, done)
                }
            }
        }
        SettingsRow {
            visible: !!rows.input.clickpad
            title: "Right-click by pressing"
            pickMenu: rows.page.pageMenu
            pickOptions: [["With two fingers", false], ["The bottom-right corner", true]]
            pickChosen: !!rows.input.right_click_corner
            onPickMade: corner => rows.page.set({ right_click_corner: corner }, null)
        }
        SettingsRow {
            title: "Natural scrolling"
            sub: rows.input.natural_scroll_touchpad ?? true ? "The page moves with your fingers" : "The page moves against your fingers"
            trail: Component {
                Switch {
                    checked: rows.input.natural_scroll_touchpad ?? true
                    act: (on, done) => rows.page.set({ natural_scroll_touchpad: on }, done)
                }
            }
        }
        SliderRow {
            id: scrollRow
            title: "Scroll speed"
            from: 0.1
            to: 2
            step: 0.05
            position: rows.input.scroll_speed ?? rows.defaultScrollSpeed
            value: rows.page.percent(scrollRow.snappedValue / rows.defaultScrollSpeed)
            settle: (value, done) => rows.page.set({ scroll_speed: value }, done)
        }
    }
}
