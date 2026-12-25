pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: page

    required property var command
    required property bool canType
    signal typeAsked(int usage)

    readonly property string examplesHeading: "Examples"

    name: "command"
    title: command.summary

    SettingsGroup {
        CommandDemo {
            width: page.column.width
            sample: page.command.sample
        }
    }

    Header {
        text: page.examplesHeading
        above: Tokens.groupGap
    }
    SettingsGroup {
        Repeater {
            model: page.command.usages
            CommandUsage {
                required property var modelData
                required property int index
                width: page.column.width
                objectName: "commands.example." + index
                usage: modelData
                canType: page.canType
                onTypeAsked: page.typeAsked(index)
            }
        }
    }
    PageNote {
        visible: page.command.runs !== ""
        text: `On Mars this runs ${page.command.runs}.`
    }
}
