pragma ComponentBehavior: Bound
import QtQuick

RoundedBox {
    id: pill

    property string text
    property string tone
    property color ink: Tokens.tone(tone, Theme.fg)
    readonly property bool cut: words.truncated

    readonly property int padX: 8
    readonly property real groundAlpha: tone !== "" ? 0.14 : 0.07

    implicitWidth: words.implicitWidth + 2 * padX
    implicitHeight: Tokens.chipHeight
    radius: Tokens.pillCorner(height)
    color: Theme.alpha(pill.ink, groundAlpha)
    Accessible.role: Accessible.StaticText
    Accessible.name: pill.text

    Txt {
        id: words
        anchors.centerIn: parent
        width: Math.min(implicitWidth, Math.max(0, pill.width - 2 * pill.padX))
        elide: Text.ElideRight
        text: pill.text
        size: Tokens.caption
        font.weight: Font.DemiBold
        color: pill.tone !== "" ? pill.ink : Theme.alpha(pill.ink, Tokens.secondaryAlpha)
    }
}
