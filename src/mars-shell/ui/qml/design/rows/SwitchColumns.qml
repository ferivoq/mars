pragma ComponentBehavior: Bound
import QtQuick

Header {
    id: header

    required property var columns

    trail: Component {
        Row {
            rightPadding: Tokens.chevronWidth + Tokens.chevronGap
            Repeater {
                model: header.columns
                Txt {
                    required property var modelData
                    width: Tokens.switchColumn
                    anchors.bottom: parent?.bottom
                    horizontalAlignment: Text.AlignHCenter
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
