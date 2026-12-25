pragma ComponentBehavior: Bound
import QtQuick

FocusScope {
    id: body

    required property FileBrowser browser
    required property FileKeys keys
    readonly property bool columns: browser.inColumns
    readonly property bool grid: browser.view === "grid" && !columns
    readonly property bool justNow: browser.justNowShown && browser.placesMode === "open" && browser.folder !== "" && !browser.searching && !columns
    readonly property bool paneFits: width - Tokens.pickerPreviewLeast - 1 >= Tokens.pickerListLeast
    readonly property real paneWidth: browser.previewShown && !columns && paneFits ? previewEdge.paneWidth : 0

    function reveal(index: int): void { (shown.item as FolderView)?.reveal(index) }
    function revealCursor(): void {
        if (browser.cursor >= 0)
            reveal(browser.cursor)
    }
    function moves(event: KeyEvent): bool {
        const view = shown.item as FolderView
        return (view?.key(event) ?? false) || body.keys.handle(event, view?.across ?? 1)
    }
    function itemAt(index: int): Item { return (shown.item as FolderView)?.itemAt(index) ?? body }
    function scrolled(): real { return (shown.item as FolderView)?.cells?.flick?.contentY ?? 0 }
    function scrollTo(y: real): void {
        const flick = (shown.item as FolderView)?.cells?.flick ?? null
        if (flick)
            flick.contentY = Math.max(flick.originY, Math.min(y, flick.originY + flick.contentHeight - flick.height))
    }
    function armBox(item: Item, at: point): void {
        const view = shown.item as FolderView
        if (!view || !browser.multiple)
            return
        const spot = view.mapFromItem(item, at)
        boxDraw.folder = view.folderUnder(spot)
        boxDraw.arm(view.contains(spot) ? view.cellsUnder(spot) : null, item.mapToItem(null, at))
    }
    function letGoBox(): void { boxDraw.cancel() }

    activeFocusOnTab: true
    Accessible.role: Accessible.List
    Keys.onPressed: event => {
        if (body.browser.drawing) {
            if (event.key === Qt.Key_Escape)
                body.browser.cancelBox()
            event.accepted = true
            return
        }
        if (event.key === Qt.Key_Escape && body.browser.escapeClearsChoice && body.browser.chosen.length > 0) {
            body.browser.clearChosen()
            event.accepted = true
            return
        }
        if (event.key === Qt.Key_Escape && body.browser.searching) {
            body.browser.clearSearch()
            event.accepted = true
            return
        }
        if (event.key === Qt.Key_Backtab) {
            ListKeys.leaveBack(body)
            event.accepted = true
            return
        }
        event.accepted = body.moves(event)
    }

    BoxDraw {
        id: boxDraw
        property string folder: ""
        anchors.fill: parent
        onBegan: modifiers => body.browser.beginBox(boxDraw.folder, modifiers)
        onStretched: (cells, across, rightward, downward) => body.browser.stretchBox(cells, across, rightward, downward)
        onEnded: body.browser.endBox()
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: mouse => {
            body.forceActiveFocus()
            if (mouse.button === Qt.RightButton)
                body.browser.menu.popup(body, mouse.x, mouse.y, body.browser.fileMenu.choicesFor(null), "")
            else if (mouse.button === Qt.LeftButton)
                body.armBox(body, Qt.point(mouse.x, mouse.y))
        }
        onClicked: mouse => {
            if (mouse.button === Qt.LeftButton)
                body.browser.clearChosen()
        }
    }

    FileCarry {
        anchors.fill: listSide
        browser: body.browser
        into: body.browser.folder
    }
    Column {
        id: listSide
        width: body.width - body.paneWidth - (body.paneWidth > 0 ? 1 : 0)
        height: body.height

        JustNow {
            id: strip
            browser: body.browser
            width: listSide.width
            following: body.justNow
        }
        Loader {
            id: shown
            width: listSide.width
            height: listSide.height - strip.height - (endNote.visible ? endNote.height : 0)
            onLoaded: Qt.callLater(body.revealCursor)
            sourceComponent: body.columns ? columnsView : body.grid ? gridView : listView
        }
        Footer {
            id: endNote
            visible: body.browser.endNote !== "" && !body.columns
            bottomPadding: Tokens.pad
            text: body.browser.endNote
        }
    }
    Hairline {
        x: listSide.width
        vertical: true
        height: body.height
        visible: body.paneWidth > 0
    }
    PreviewPane {
        x: listSide.width + 1
        width: body.paneWidth
        height: body.height
        visible: body.paneWidth > 0
        browser: body.browser
    }
    PaneEdge {
        id: previewEdge
        name: "files.preview"
        standard: Tokens.pickerPreview
        least: Tokens.pickerPreviewLeast
        most: Tokens.pickerPreviewWidest
        room: body.width - Tokens.pickerListLeast - 1
        growsLeft: true
        x: listSide.width - width / 2
        height: body.height
        visible: body.paneWidth > 0
    }

    Component { id: listView; FolderList { browser: body.browser } }
    Component { id: gridView; FolderGrid { browser: body.browser } }
    Component { id: columnsView; FolderColumns { browser: body.browser } }
}
