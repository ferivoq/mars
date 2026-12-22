pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: shortcut

    required property var binding
    required property bool recordingHere
    required property int recordingAt
    required property string refusal
    required property bool acting
    required property var turnOnOff
    signal recordAsked(int at)
    signal recordCancelled()
    signal keysPressed(var modifiers, int keycode)
    signal removeKeysAsked(int at)
    signal resetAsked()
    signal editAsked()
    signal removeAsked()

    readonly property bool addedRow: binding.state === "added"
    readonly property bool inFamily: (binding.family ?? null) !== null
    readonly property bool editable: binding.editable || addedRow
    readonly property bool turnedOff: binding.state === "off"
    readonly property bool switchable: editable && !addedRow && !inFamily
    readonly property bool resettable: ["changed", "taken"].includes(binding.state)
    readonly property bool changeable: editable && !turnedOff
    readonly property bool addable: changeable && !inFamily
    readonly property bool removable: addable && binding.keys.length > 1
    readonly property bool recordingNew: recordingHere && recordingAt < 0
    readonly property var listed: binding.combos.length > 0 ? binding.combos : turnedOff ? (binding.defaults ?? []) : [[]]
    readonly property string defaultsText: (binding.defaults ?? []).map(combo => combo.join("+")).join(" or ")
    readonly property string keysHeading: "Keys"
    readonly property string addKeysText: "Add other keys"
    readonly property string onText: "On"
    readonly property string removeText: "Remove shortcut"
    readonly property string familyHint: `Hold the new keys and press any of ${binding.family}`

    name: "shortcut"
    title: binding.description

    SettingsGroup {
        ShortcutDemo {
            width: shortcut.column.width
            binding: shortcut.binding
        }
    }

    Header {
        text: shortcut.keysHeading
        above: Tokens.groupGap
    }
    SettingsGroup {
        Repeater {
            model: shortcut.listed
            ShortcutKeyRow {
                required property var modelData
                required property int index
                combo: modelData
                faded: shortcut.turnedOff
                recording: shortcut.recordingHere && shortcut.recordingAt === index
                changeable: shortcut.changeable
                removable: shortcut.removable
                modifiersOnly: shortcut.inFamily
                acting: shortcut.acting
                hint: shortcut.inFamily ? shortcut.familyHint : ""
                refusal: recording ? shortcut.refusal : ""
                onChangeAsked: shortcut.recordAsked(index)
                onRemoveAsked: shortcut.removeKeysAsked(index)
                onRecordCancelled: shortcut.recordCancelled()
                onKeysPressed: (modifiers, keycode) => shortcut.keysPressed(modifiers, keycode)
            }
        }
        ShortcutKeyRow {
            visible: shortcut.recordingNew
            combo: []
            recording: shortcut.recordingNew
            refusal: shortcut.refusal
            onRecordCancelled: shortcut.recordCancelled()
            onKeysPressed: (modifiers, keycode) => shortcut.keysPressed(modifiers, keycode)
        }
        SettingsRow {
            visible: shortcut.addable && !shortcut.recordingNew
            title: shortcut.addKeysText
            titleColor: Theme.accent
            clickable: true
            enabled: !shortcut.acting
            onClicked: shortcut.recordAsked(-1)
        }
    }
    PageNote {
        visible: shortcut.binding.state === "taken"
        text: `${shortcut.defaultsText} is used by ${shortcut.binding.taken_by}.`
    }
    PageNote {
        visible: !shortcut.editable
        text: "These keys can’t be changed here."
    }

    Gap {
        height: Tokens.groupGap
        visible: shortcut.switchable || shortcut.resettable
    }
    SettingsGroup {
        visible: shortcut.switchable || shortcut.resettable
        SettingsRow {
            visible: shortcut.switchable
            title: shortcut.onText
            trail: Component {
                Switch {
                    checked: !shortcut.turnedOff
                    act: (on, done) => shortcut.turnOnOff(on, done)
                }
            }
        }
        SettingsRow {
            visible: shortcut.resettable
            title: `Back to ${shortcut.defaultsText !== "" ? shortcut.defaultsText : "defaults"}`
            clickable: true
            enabled: !shortcut.acting
            onClicked: shortcut.resetAsked()
            trail: Component {
                Glyph {
                    text: Tokens.glyphRestart
                    color: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
                }
            }
        }
    }

    Gap {
        height: Tokens.groupGap
        visible: shortcut.addedRow
    }
    SettingsGroup {
        visible: shortcut.addedRow
        SettingsRow {
            title: shortcut.binding.added?.app !== undefined ? "Opens" : "Runs"
            value: shortcut.binding.added?.app ?? shortcut.binding.added?.command ?? ""
            trail: Component {
                Button {
                    text: "Edit…"
                    filled: true
                    enabled: !shortcut.acting
                    onClicked: shortcut.editAsked()
                }
            }
        }
        SettingsRow {
            title: shortcut.removeText
            destructive: true
            clickable: true
            enabled: !shortcut.acting
            onClicked: shortcut.removeAsked()
        }
    }
}
