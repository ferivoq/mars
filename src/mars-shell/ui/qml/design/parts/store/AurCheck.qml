pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: line

    required property string name
    property string detail
    required property real most
    property string mark
    property bool chosen: false
    property bool partly: false
    readonly property real wordsX: check.implicitWidth + Tokens.gap
    signal toggled()

    readonly property int padY: 4
    readonly property real nameLeastShare: 0.3
    readonly property real markMostShare: 0.45
    readonly property real wordsRoom: Math.max(0, most - wordsX)
    readonly property real markRoom: mark !== "" ? pill.width + Tokens.gap : 0
    readonly property real detailRoom: detail !== "" ? versions.implicitWidth + Tokens.gap : 0
    readonly property string wholeWords: [name, detail, mark].filter(words => words !== "").join(", ")

    implicitWidth: wordsX + title.width + (detail !== "" ? versions.width + Tokens.gap : 0) + markRoom
    implicitHeight: Math.max(check.implicitHeight, title.implicitHeight, Tokens.chipHeight) + 2 * padY
    activeFocusOnTab: true
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Space) {
            event.accepted = true
            line.toggled()
        }
    }
    Accessible.role: Accessible.CheckBox
    Accessible.name: line.wholeWords
    Accessible.checkable: true
    Accessible.checked: line.chosen
    Accessible.checkStateMixed: line.partly
    Accessible.onToggleAction: line.toggled()
    Accessible.onPressAction: line.toggled()

    Tint {
        id: ground
        x: -Tokens.disclosureOverhang
        width: line.width + 2 * Tokens.disclosureOverhang
        height: line.height
        Concentric.minimum: Tokens.control
        radius: Concentric.largest
        level: hover.hovered ? Tokens.hoverBare : 0
        firm: tap.pressed ? Tokens.selected : 0
    }
    RoundCheck {
        id: check
        anchors.verticalCenter: parent.verticalCenter
        chosen: line.chosen
        partly: line.partly
    }
    Row {
        x: line.wordsX
        height: line.height
        spacing: Tokens.gap

        Txt {
            id: title
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, Math.max(line.wordsRoom * line.nameLeastShare, line.wordsRoom - line.markRoom - line.detailRoom))
            role: "strong"
            elide: Text.ElideRight
            text: line.name
        }
        Txt {
            id: versions
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, Math.max(0, line.wordsRoom - title.width - Tokens.gap - line.markRoom))
            visible: text !== ""
            role: "meta"
            num: true
            elide: Text.ElideRight
            text: line.detail
        }
        StatusPill {
            id: pill
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, line.wordsRoom * line.markMostShare)
            visible: text !== ""
            tone: "attention"
            text: line.mark
        }
    }
    TipHover {
        id: hover
        text: title.truncated || versions.truncated || pill.cut ? line.wholeWords : ""
    }
    TapHandler {
        id: tap
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: line.toggled()
    }
    FocusRing {
        visible: line.activeFocus
        around: ground
        cornerRadius: ground.radius
    }
}
