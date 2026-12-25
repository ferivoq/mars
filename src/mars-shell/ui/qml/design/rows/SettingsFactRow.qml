pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    property string fact
    property string about

    readonly property real factShare: 0.62

    titleColor: Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
    fitsTrail: true
    Accessible.role: Accessible.StaticText
    Accessible.name: [title, fact, about].filter(words => words !== "").join(", ")
    trail: Component {
        Column {
            width: Math.min(Math.max(factText.implicitWidth, aboutText.implicitWidth), row.width * row.factShare)
            Txt {
                id: factText
                width: parent.width
                horizontalAlignment: Text.AlignRight
                wrapMode: Text.Wrap
                num: true
                text: row.fact
            }
            Txt {
                id: aboutText
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignRight
                wrapMode: Text.Wrap
                role: "sub"
                num: true
                text: row.about
            }
        }
    }
}
