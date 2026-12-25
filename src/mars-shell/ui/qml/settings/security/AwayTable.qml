pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: table

    required property var idle
    required property var act
    required property var columns
    required property Menu menu
    property alias first: heading.first
    readonly property list<string> steps: ["dim", "lock", "screen_off", "sleep"]
    readonly property list<int> durations: [60, 120, 180, 300, 600, 900, 1800, 3600]
    readonly property bool sleepsNever: columns.every(column => idle[column.key]?.sleep === 0)

    function spoken(seconds: int): string {
        if (seconds === 0)
            return "Never"
        if (seconds % 3600 === 0)
            return seconds === 3600 ? "1 hour" : `${seconds / 3600} hours`
        const minutes = Math.floor(seconds / 60)
        const rest = seconds % 60
        if (minutes === 0)
            return `${rest} s`
        return rest === 0 ? `${minutes} min` : `${minutes} min ${rest} s`
    }
    function timesOffered(chosen: var): var {
        const listed = chosen > 0 && !durations.includes(chosen)
            ? durations.concat([chosen]).sort((a, b) => a - b) : durations
        return listed.map(seconds => [spoken(seconds), seconds]).concat([["Never", 0]])
    }
    function keptInOrder(step: string, seconds: int, now: var): var {
        const change = { [step]: seconds }
        if (seconds === 0)
            return change
        const at = steps.indexOf(step)
        steps.forEach((other, index) => {
            const time = now[other] ?? 0
            if (time > 0 && (index > at && time < seconds || index < at && time > seconds))
                change[other] = seconds
        })
        return change
    }

    width: parent ? parent.width : 0

    component AwayRow: PickColumnsRow {
        required property string key
        objectName: "lock." + key
        columns: table.columns
        valueFor: source => table.idle[source]?.[key]
        menu: table.menu
    }
    component StepRow: AwayRow {
        optionsFor: table.timesOffered
        act: (source, seconds, done) => table.act({ [source]: table.keptInOrder(key, seconds, table.idle[source]) }, done)
    }

    PickColumns {
        id: heading
        text: "When you’re away"
        columns: table.columns
    }
    SettingsGroup {
        StepRow { key: "dim"; title: "Dim the screen after" }
        StepRow { key: "lock"; title: "Lock after" }
        StepRow { key: "screen_off"; title: "Turn the screen off after" }
        StepRow {
            key: "sleep"
            title: "Sleep after"
            sub: table.idle.virtual_machine && table.sleepsNever ? "Never by default in a virtual machine" : ""
        }
        AwayRow {
            key: "lid"
            visible: !!table.idle.has_lid
            title: "When the lid closes"
            optionsFor: () => [["Sleep", "sleep"], ["Lock", "lock"], ["Do nothing", "nothing"]]
            act: (source, picked, done) => table.act({ [source]: { lid: picked } }, done)
        }
    }
    Gap {}
    PageNote { text: "Music only holds off sleep. Video keeps the screen on." }
}
