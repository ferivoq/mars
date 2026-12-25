pragma ComponentBehavior: Bound
import QtQuick

Flickable {
    id: pills
    property var choices: []
    property var chosen: null
    property var act: null
    property bool unchosenShowsNone: false
    readonly property real disabledOpacity: 0.5
    readonly property var asked: hold.shown
    readonly property var shown: unchosenShowsNone && asked === null ? null
        : !choices.length || choices.some(c => c.key === asked) ? asked : choices[0].key
    signal picked(var key)

    implicitWidth: row.implicitWidth
    implicitHeight: row.implicitHeight
    contentWidth: row.implicitWidth
    flickableDirection: Flickable.HorizontalFlick
    boundsBehavior: Flickable.StopAtBounds
    clip: true
    opacity: enabled ? 1 : disabledOpacity
    layer.enabled: !enabled
    PixelSnap.active: layer.enabled

    function pick(key: var): void {
        picked(key)
        hold.choose(key, act)
    }
    function choose(key: var): void { chosen = key }

    HeldPick { id: hold; inEffect: pills.chosen }
    WheelSideways { flickable: pills }

    Row {
        id: row
        spacing: 6
        Repeater {
            model: pills.choices
            delegate: PillButton {
                required property var modelData
                text: modelData.name
                count: modelData.count ?? 0
                active: modelData.key === pills.shown
                onClicked: pills.pick(modelData.key)
            }
        }
    }
}
