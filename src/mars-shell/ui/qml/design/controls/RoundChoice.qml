pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: choice

    property string glyph
    property string name
    property bool chosen: false
    signal picked()

    implicitWidth: Tokens.roundChoice
    implicitHeight: Tokens.roundChoice + (name !== "" ? Tokens.roundChoiceNameGap + label.implicitHeight : 0)
    activeFocusOnTab: true
    Keys.onPressed: event => {
        if (ListKeys.activates(event)) {
            event.accepted = true
            choice.picked()
        }
    }
    Accessible.role: Accessible.RadioButton
    Accessible.name: choice.name
    Accessible.checkable: true
    Accessible.checked: choice.chosen
    Accessible.onPressAction: choice.picked()

    Nudge {
        id: disc
        anchors.horizontalCenter: parent.horizontalCenter
        width: Tokens.roundChoice
        height: Tokens.roundChoice
        pressed: tap.pressed

        RoundedBox {
            width: disc.width
            height: disc.height
            radius: Tokens.pill
            color: choice.chosen ? Theme.accent
                 : Theme.alpha(Theme.fg, tap.pressed ? Tokens.selected : Tokens.fill + (hover.hovered ? Tokens.hover : 0))
            Behavior on color { ColorAnimation { duration: Tokens.stateMs } }

            Glyph {
                anchors.centerIn: parent
                visible: choice.glyph !== ""
                text: choice.glyph
                font.pixelSize: Tokens.roundChoiceGlyph
                color: choice.chosen ? Theme.bg : Theme.fg
                Behavior on color { ColorAnimation { duration: Tokens.stateMs } }
            }
        }
    }
    FocusRing {
        visible: choice.activeFocus
        around: disc
        cornerRadius: disc.width / 2
    }
    Txt {
        id: label
        y: Tokens.roundChoice + Tokens.roundChoiceNameGap
        width: choice.width
        visible: choice.name !== ""
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        maximumLineCount: 2
        elide: Text.ElideRight
        size: Tokens.caption
        text: choice.name
        color: choice.chosen ? Theme.fg : Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
    }

    TipHover {
        id: hover
        text: label.truncated ? choice.name : ""
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        id: tap
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: choice.picked()
    }
}
