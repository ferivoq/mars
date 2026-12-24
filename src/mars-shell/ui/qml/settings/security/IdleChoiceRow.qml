pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    required property var idle
    required property var act
    required property string key
    property var inEffect: idle[key]
    property var change: picked => ({ [key]: picked })
    readonly property HeldPick choicePick: HeldPick { inEffect: row.inEffect }

    objectName: "lock." + key
    pickChosen: choicePick.shown
    onPickMade: picked => choicePick.choose(picked, (asked, done) => act(change(asked), done))
}
