pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: fileItem

    required property FileBrowser browser
    required property var file
    required property int index
    property bool ancestor: false
    property bool chosenHere: browser.isChosen(file.path)
    property bool picks: false
    property real tintInset: 0
    property size tickReach
    property rect arrivingBox
    property rect fileBox
    property Item nameSlot: null
    property real nameAlign: 0
    property real nameSize: Tokens.body
    readonly property int tick: browser.zoomed(Tokens.pickerTick)
    readonly property var arriving: file.arriving ?? null
    readonly property bool ticking: browser.ticking && !ancestor && file.matches === true
    readonly property bool renamingHere: browser.renaming !== "" && browser.renaming === file.path
    signal picked()
    signal menuAsked(real x, real y)

    function onTick(position: point): bool {
        return position.x < tickReach.width && position.y < tickReach.height
    }
    function lifts(position: point): bool {
        return !browser.multiple || chosenHere
            || (position.x >= fileBox.x && position.x < fileBox.x + fileBox.width
                && position.y >= fileBox.y && position.y < fileBox.y + fileBox.height)
    }
    function tap(modifiers: int, position: point, touch: bool): void {
        browser.focusList()
        if (ticking && (touch || onTick(position)))
            browser.toggle(index)
        else if (ancestor)
            picked()
        else
            browser.choose(index, modifiers)
    }

    onRenamingHereChanged: if (renamingHere) browser.renameIn(fileItem)
    Component.onCompleted: if (renamingHere) browser.renameIn(fileItem)
    Keys.onPressed: event => event.accepted = fileItem.renamingHere
    Accessible.role: Accessible.ListItem
    Accessible.name: fileItem.file.name
    Accessible.description: Format.fileKind(fileItem.file.kind)
    Accessible.selectable: !fileItem.ancestor
    Accessible.selected: fileItem.chosenHere
    opacity: file.matches ? 1 : Tokens.disabledAlpha

    ChoiceTint {
        anchors.fill: parent
        anchors.margins: fileItem.tintInset
        chosen: fileItem.chosenHere
        hovered: hover.hovered
        taking: carry.lit
        cueing: carry.cueing
        cursor: !fileItem.ancestor && fileItem.browser.cursor === fileItem.index
        ringed: cursor && fileItem.browser.roaming
    }

    Loader {
        id: arrivingLine
        z: 1
        active: fileItem.arriving !== null
        x: fileItem.arrivingBox.x
        y: fileItem.arrivingBox.y
        width: fileItem.arrivingBox.width
        sourceComponent: ProgressLine {
            width: arrivingLine.width
            progress: fileItem.arriving?.fraction ?? 0
        }
    }

    FileCarry {
        id: carry
        anchors.fill: parent
        z: 1
        browser: fileItem.browser
        file: fileItem.file.id === "" ? null : fileItem.file
        into: fileItem.file.kind === "folder" && !fileItem.browser.inArchive ? fileItem.file.path : ""
        opens: true
        takes: at => fileItem.lifts(at)
        onPassed: at => fileItem.browser.armBox(fileItem, at)
    }
    HoverHandler { id: hover }
    TapHandler {
        id: leftTap
        gesturePolicy: TapHandler.ReleaseWithinBounds
        acceptedButtons: Qt.LeftButton
        onTapped: (point, button) => {
            fileItem.tap(leftTap.point.modifiers, point.position, point.device.type === PointerDevice.TouchScreen)
            if (fileItem.arriving)
                fileItem.browser.progressAsked(arrivingLine, fileItem.arriving.job, "")
        }
        onLongPressed: {
            if (leftTap.point.device.type === PointerDevice.TouchScreen && !fileItem.ancestor && fileItem.browser.multiple)
                fileItem.browser.toggle(fileItem.index)
        }
        onDoubleTapped: {
            if (!fileItem.picks && !fileItem.ancestor)
                fileItem.browser.open(fileItem.index)
            else if (fileItem.picks && !fileItem.browser.opensAsFolder(fileItem.file) && fileItem.file.matches)
                fileItem.browser.activated(fileItem.file.path)
        }
    }
    NewWindowTap {
        browser: fileItem.browser
        folder: fileItem.browser.opensInNewWindow(fileItem.file) ? fileItem.file.path : ""
    }
    SecondaryTap {
        holds: !fileItem.browser.multiple
        onAsked: (x, y) => {
            if (fileItem.ancestor)
                fileItem.menuAsked(x, y)
            else
                fileItem.browser.showMenu(fileItem.index, fileItem.file, fileItem, x, y)
        }
    }
}
