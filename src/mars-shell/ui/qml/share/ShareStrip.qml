pragma ComponentBehavior: Bound
import QtQuick

Appear {
    id: strip

    required property SharePicker picker
    readonly property int around: 6
    readonly property int lead: 8

    origin: Qt.point(0.5, 1)
    lift: 16

    Glass {
        pill: true
        inset: strip.around
        MouseArea {
            width: row.width
            height: row.height
            acceptedButtons: Qt.AllButtons
        }
        Row {
            id: row
            spacing: Tokens.relatedGap
            leftPadding: strip.lead

            Txt {
                anchors.verticalCenter: parent.verticalCenter
                rightPadding: Tokens.relatedGap
                role: "sub"
                text: "Workspaces"
            }
            Repeater {
                model: strip.picker.workspaces
                WorkspaceDots {
                    required property var modelData
                    y: (row.height - height) / 2
                    label: modelData.label ?? `${modelData.num}`
                    windows: modelData.windows.length
                    current: modelData.num === strip.picker.active
                    holdsChoice: strip.picker.chosenWindow?.num === modelData.num
                    onClicked: strip.picker.view(modelData.num)
                }
            }
        }
    }
}
