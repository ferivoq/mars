pragma ComponentBehavior: Bound
import QtQuick

Header {
    id: header

    required property var columns
    required property int columnWidth
    property int titleAlignment: Text.AlignHCenter
    property real roomAfter: 0

    trail: Component {
        Row {
            rightPadding: header.roomAfter
            Repeater {
                model: header.columns
                Txt {
                    required property var modelData
                    width: header.columnWidth
                    anchors.bottom: parent?.bottom
                    horizontalAlignment: header.titleAlignment
                    wrapMode: Text.Wrap
                    role: "caption"
                    color: modelData.inUse ? Theme.fgBright : Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
                    font.weight: modelData.inUse ? Font.Medium : Tokens.weight
                    text: modelData.title
                }
            }
        }
    }
}
