pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property var idle: idleTopic.data
    readonly property bool hasBattery: !!idle.on_battery
    readonly property bool onAc: batteryTopic.data.ac !== false
    readonly property var columns: hasBattery
        ? [{ key: "on_battery", title: "On battery", inUse: !onAc }, { key: "on_charger", title: "On charger", inUse: onAc }]
        : [{ key: "on_charger", title: "", inUse: false }]

    function set(change: var, then: var): void {
        run("idle.set", change, then)
    }

    Topic { id: idleTopic; name: "idle" }
    Topic { id: batteryTopic; name: page.hasBattery ? "power.battery" : "" }
    aside: Menu { id: menu }

    component ChoiceRow: IdleChoiceRow {
        idle: page.idle
        act: page.set
        pickMenu: menu
    }

    component BatteryRow: ChoiceRow {
        inEffect: page.idle.battery?.[key]
        change: level => ({ battery: { [key]: level } })
        pickOptions: (page.idle.battery?.choices?.[key] ?? []).map(level => [level === 0 ? "Off" : `${level}%`, level])
    }

    AwakeRows {
        id: awakeRows
        page: page
    }
    AwayTable {
        first: !awakeRows.visible
        idle: page.idle
        act: page.set
        columns: page.columns
        menu: menu
    }

    Header { text: "Sleep" }
    SettingsGroup {
        ChoiceRow {
            key: "power_button"
            title: "Power button"
            pickOptions: [["Sleep", "sleep"], ["Power menu", "menu"], ["Shut down", "power_off"], ["Do nothing", "nothing"]]
        }
        ChoiceRow {
            key: "hibernate_after"
            visible: page.idle.hibernate_after !== undefined
            title: "Hibernate after"
            sub: "After this long asleep on battery. It uses no power, but takes longer to wake"
            pickOptions: [["2 hours", 7200], ["6 hours", 21600], ["12 hours", 43200], ["1 day", 86400], ["Never", 0]]
        }
    }

    Header { text: "Lock screen" }
    LockScreenSection {
        idle: page.idle
        act: page.set
        menu: menu
    }

    Header { text: "Low battery"; visible: !!page.idle.battery }
    SettingsGroup {
        visible: !!page.idle.battery
        BatteryRow {
            key: "warn_at"
            title: "Warn at"
            sub: "For your Bluetooth devices and phones too"
        }
        BatteryRow {
            key: "saver_below"
            title: "Low power mode at"
            sub: "Also dims the screen and keyboard"
        }
    }
}
