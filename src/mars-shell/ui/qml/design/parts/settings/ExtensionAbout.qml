pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: about

    property string trouble
    property string summary
    property var uses: []
    property string size
    default property alias actions: actionFlow.data

    topPadding: Tokens.controlGap
    bottomPadding: Tokens.pad
    spacing: Tokens.pad

    Txt {
        width: Math.min(parent.width, Tokens.readWidth)
        visible: about.trouble !== ""
        role: "body"
        wrapMode: Text.Wrap
        text: about.trouble
    }
    Txt {
        width: Math.min(parent.width, Tokens.readWidth)
        visible: about.summary !== ""
        wrapMode: Text.Wrap
        text: about.summary
    }
    Column {
        width: parent.width
        visible: about.uses.length > 0
        spacing: Tokens.controlGap
        Txt {
            role: "sub"
            text: "Through Mars, it can"
        }
        Repeater {
            model: about.uses
            Item {
                id: use
                required property var modelData
                width: parent.width
                height: words.height
                Glyph {
                    id: mark
                    width: Tokens.glyph
                    height: Math.min(parent.height, words.lineHeightOfOne)
                    horizontalAlignment: Text.AlignHCenter
                    text: use.modelData.glyph
                    font.pixelSize: Tokens.body
                    color: Theme.alpha(Theme.fg, Tokens.tertiaryAlpha)
                }
                Txt {
                    id: words
                    readonly property real lineHeightOfOne: height / Math.max(1, lineCount)
                    x: mark.width + Tokens.gap
                    width: Math.min(parent.width, Tokens.readWidth) - x
                    role: "body"
                    wrapMode: Text.Wrap
                    text: use.modelData.words
                }
            }
        }
    }
    Item {
        width: parent.width
        height: Math.max(actionFlow.height, sizeText.height)
        Flow {
            id: actionFlow
            width: parent.width - (sizeText.visible ? sizeText.width + Tokens.gap : 0)
            spacing: Tokens.gap
        }
        Txt {
            id: sizeText
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: text !== ""
            opacity: visible ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: Tokens.stateMs } }
            role: "sub"
            num: true
            text: about.size
        }
    }
}
