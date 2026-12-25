pragma ComponentBehavior: Bound
import QtQuick

Row {
    id: pills

    property string mark
    property real most: 0

    readonly property real markMostShare: 0.45

    spacing: Tokens.gap

    StatusPill { text: "AUR" }
    StatusPill {
        id: markPill
        width: Math.min(implicitWidth, pills.most * pills.markMostShare)
        visible: pills.mark !== ""
        tone: "attention"
        text: pills.mark

        TipHover { text: markPill.cut ? pills.mark : "" }
    }
}
