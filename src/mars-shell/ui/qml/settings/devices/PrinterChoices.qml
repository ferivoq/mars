pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: group

    required property PrintersPage page
    required property var printer

    width: parent?.width ?? 0
    visible: [printer.paper, printer.sides, printer.colour].some(choice => !!choice)

    function set(setting: string, value: string, done: var): void {
        group.page.runFor(setting, "printers.set", { printer: group.printer.id, setting: setting, value: value }, done)
    }

    component ChoiceRow: SettingsRow {
        id: row
        required property string setting
        readonly property var offer: group.printer[row.setting] ?? null
        readonly property HeldPick pick: HeldPick { inEffect: row.offer?.chosen ?? "" }
        visible: row.offer !== null
        pickMenu: group.page.pageMenu
        pickOptions: row.offer?.offered ?? []
        pickChosen: row.pick.shown
        onPickMade: value => row.pick.choose(value, (picked, done) => group.set(row.setting, picked, done))
    }

    Header { text: "When you print" }
    SettingsGroup {
        ChoiceRow { setting: "paper"; title: "Paper" }
        ChoiceRow { setting: "sides"; title: "Sides" }
        SettingsRow {
            id: colourRow
            readonly property var offer: group.printer.colour ?? null
            visible: offer !== null
            title: "Colour"
            trail: Component {
                Segmented {
                    choices: (colourRow.offer?.offered ?? []).map(([name, key]) => ({ key: key, name: name }))
                    chosen: colourRow.offer?.chosen ?? ""
                    act: (value, done) => group.set("colour", value, done)
                }
            }
        }
    }
}
