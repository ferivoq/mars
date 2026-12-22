pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: carry

    required property FileBrowser browser
    property var file: null
    property string into: ""
    property bool opens: false
    property alias takes: lift.takes
    readonly property bool hot: target.containsDrag && browser.refusedOver !== carry
    readonly property string opening: target.containsDrag && opens && into !== browser.target && !browser.liftedFiles.holds(into) ? into : ""
    readonly property bool cueing: browser.dragPeek.cueing && browser.dragPeek.over === carry
    readonly property bool lit: hot || cueing
    readonly property bool justAppeared: browser.dragPeek.waitsForMove && into !== browser.folder

    signal passed(point at)

    onOpeningChanged: browser.dragPeek.restOn(carry)
    Component.onDestruction: if (lift.active) browser.liftedFiles.letGo()

    FileLift {
        id: lift
        enabled: carry.browser.lifts && carry.file !== null && carry.browser.renaming !== carry.file.path
        onPassed: at => carry.passed(at)
        onActiveChanged: {
            if (active)
                carry.browser.liftedFiles.lift(carry.file)
            else
                carry.browser.liftedFiles.letGo()
        }
    }
    DropArea {
        id: target
        anchors.fill: parent
        enabled: carry.browser.carries && carry.into !== "" && !carry.justAppeared
        keys: ["text/uri-list"]
        onEntered: drag => carry.browser.dropHovered(carry.into, drag, carry)
        onPositionChanged: drag => carry.browser.dropHovered(carry.into, drag, carry)
        onExited: carry.browser.dropLeft(carry)
        onDropped: drop => carry.browser.droppedOn(carry.into, drop)
    }
}
