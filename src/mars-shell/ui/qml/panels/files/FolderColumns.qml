pragma ComponentBehavior: Bound
import QtQuick

FolderView {
    id: columns

    readonly property var trail: browser.trail
    readonly property int active: browser.crumbs.length - 1
    readonly property bool previewing: browser.hasChoice && browser.opened === ""
    property var ownWidths: ({})
    property bool glides: false
    property var menuOnArrival: null
    readonly property real lanesWidth: {
        let sum = 0
        for (let at = 0; at < lanePaths.count; ++at)
            sum += widthOf(lanePaths.get(at).path)
        return sum
    }
    readonly property real previewLeast: Math.max(browser.columnWidth, Tokens.pickerColumnsPreview)
    readonly property real besideActive: browser.opened !== "" ? Math.max(widthOf(browser.opened), previewLeast)
                                         : previewing ? previewLeast : 0
    readonly property real activeEnd: {
        let sum = 0
        for (let at = 0; at <= active && at < trail.length; ++at)
            sum += widthOf(trail[at].path)
        return sum
    }

    function reveal(index: int): void {
        arrange()
        columnAt(active)?.reveal(index)
    }
    function itemAt(index: int): Item { return columnAt(active)?.itemAt(index) ?? null }
    function columnAt(at: int): FolderColumn { return lanes.itemAt(at) as FolderColumn }
    function laneUnder(at: point): FolderColumn { return lanesRow.childAt(strip.contentX + at.x, at.y) as FolderColumn }
    function cellsUnder(at: point): CellsView { return laneUnder(at)?.cells ?? null }
    function folderUnder(at: point): string { return laneUnder(at)?.path ?? browser.folder }
    function widthOf(path: string): real { return ownWidths[path] ?? browser.columnWidth }

    function resize(path: string, wanted: real, all: bool): void {
        const width = fit.clamped(wanted)
        if (all) {
            browser.columnWidth = width
            ownWidths = ({})
        } else {
            ownWidths = Object.assign({}, ownWidths, { [path]: width })
        }
    }

    function pick(path: string, row: var): void {
        if (path !== browser.folder)
            browser.goTo(path)
        browser.chooseFile(row)
    }

    function menuFor(path: string, row: var, at: Item, x: real, y: real): void {
        if (row)
            pick(path, row)
        else
            browser.goTo(path)
        menuOnArrival = { folder: path, row: row, at: at, x: x, y: y }
        showArrivedMenu()
    }

    function showArrivedMenu(): void {
        if (menuOnArrival && browser.placeKnown)
            menuArriving.restart()
    }

    function popArrivedMenu(): void {
        const asked = menuOnArrival
        menuOnArrival = null
        if (!asked?.at || browser.folder !== asked.folder)
            return
        const stillChosen = asked.row ? browser.chosen.length === 1 && browser.chosen[0] === asked.row.path : browser.chosen.length === 0
        if (!stillChosen)
            return
        glides = false
        arrange()
        browser.menu.popup(asked.at, asked.x, asked.y, browser.fileMenu.choicesFor(asked.row), "")
    }

    function key(event: KeyEvent): bool {
        if (event.modifiers & (Qt.ControlModifier | Qt.ShiftModifier | Qt.AltModifier))
            return false
        if (event.key === Qt.Key_Right) {
            const rows = browser.opened !== "" ? columnAt(active + 1)?.rows ?? null : null
            if (rows && rows.count > 0 && rows.get(0).id !== "")
                pick(browser.opened, rows.get(0))
            return true
        }
        if (event.key === Qt.Key_Left) {
            if (active > 0)
                browser.goToFile(trail[active - 1].path, trail[active].path)
            return true
        }
        return false
    }

    function sync(): void {
        if (trail.length === 0)
            return
        let same = 0
        while (same < lanePaths.count && same < trail.length && lanePaths.get(same).path === trail[same].path)
            ++same
        if (same < lanePaths.count && same < trail.length) {
            lanePaths.setProperty(same, "path", trail[same].path)
            ++same
        }
        if (same < lanePaths.count)
            lanePaths.remove(same, lanePaths.count - same)
        for (let at = same; at < trail.length; ++at)
            lanePaths.append({ path: trail[at].path })
    }

    function settle(): void {
        const lane = columnAt(active)
        if (!lane)
            return
        const room = strip.width
        const end = lane.x + lane.width + besideActive
        const shownFrom = Math.max(slide.target, end - room)
        const to = Math.max(0, Math.min(shownFrom, lane.x, strip.contentWidth - room))
        if (glides)
            slide.target = to
        else
            slide.jump(to)
    }

    function arrange(): void {
        sync()
        lanesRow.forceLayout()
        settle()
    }

    onTrailChanged: arranging.ask()
    onBesideActiveChanged: arranging.ask()
    Connections {
        target: columns.browser
        function onChosenChanged(): void { columns.glides = columns.browser.tapping }
        function onPlaceStateChanged(): void { columns.showArrivedMenu() }
    }
    Component.onCompleted: arrange()

    ListModel { id: lanePaths }
    BeforeFrame {
        id: arranging
        onDue: columns.arrange()
    }
    Timer {
        id: menuArriving
        interval: 0
        onTriggered: columns.popArrivedMenu()
    }
    Spring {
        id: slide
        feel: Feels.glide
        onValueChanged: if (!strip.moving) strip.contentX = value
    }
    ColumnFit {
        id: fit
        least: columns.browser.zoomed(Tokens.pickerColumnLeast)
        most: Tokens.pickerColumnMost
        rowRoom: columns.browser.zoomed(Tokens.pickerColumnRowRoom)
        font: nameFont.font
    }
    Txt { id: nameFont; visible: false }

    Flickable {
        id: strip
        width: columns.width
        height: columns.height
        contentWidth: Math.max(lanesRow.width, columns.activeEnd + columns.besideActive)
        acceptedButtons: Qt.NoButton
        contentHeight: height
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentWidth > width
        clip: true
        onWidthChanged: {
            columns.glides = false
            columns.settle()
        }
        onMovementEnded: slide.jump(contentX)

        Row {
            id: lanesRow
            height: strip.height
            onWidthChanged: arranging.ask()

            Repeater {
                id: lanes
                model: lanePaths
                FolderColumn {
                    id: lane
                    required property int index
                    browser: columns.browser
                    next: columns.trail[lane.index + 1]?.path ?? ""
                    width: columns.widthOf(lane.path)
                    height: lanesRow.height
                    onPicked: row => columns.browser.byTap(() => columns.pick(lane.path, row))
                    onMenuAsked: (row, at, x, y) => columns.menuFor(lane.path, row, at, x, y)
                    onResized: (wanted, all) => columns.resize(lane.path, wanted, all)
                    onFitAsked: columns.resize(lane.path, fit.fit(lane.rows), false)
                }
            }
            PreviewPane {
                width: Math.max(columns.previewLeast, strip.width - columns.lanesWidth)
                height: lanesRow.height
                visible: columns.previewing
                browser: columns.browser
            }
        }
    }
}
