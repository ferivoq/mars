pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: removal

    property string name
    property string words

    spacing: Tokens.controlGap

    Hairline { width: removal.width }
    Txt {
        width: removal.width
        topPadding: Tokens.controlGap
        role: "strong"
        wrapMode: Text.Wrap
        text: `Removes ${removal.name}`
    }
    Txt {
        width: removal.width
        bottomPadding: Tokens.controlGap
        role: "sub"
        wrapMode: Text.Wrap
        text: removal.words
    }
}
