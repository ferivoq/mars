pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: leaving

    required property string text
    required property string glyph
    required property point from
    required property point to
    readonly property real progress: exit.value

    signal gone()

    x: from.x + (to.x - from.x) * progress - width / 2
    y: from.y + (to.y - from.y) * progress - height / 2
    width: chip.width
    height: chip.height
    opacity: 1 - progress
    scale: 1 - (1 - Tokens.chipSmallest) * progress

    BarTrayChip {
        id: chip
        inert: true
        text: leaving.text
        glyph: leaving.glyph
    }
    Spring {
        id: exit
        feel: Feels.leave
        Component.onCompleted: target = 1
        onSettled: leaving.gone()
    }
}
