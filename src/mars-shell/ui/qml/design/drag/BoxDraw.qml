pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: draw

    property CellsView view: null
    property bool armed: false
    property bool drawing: false
    property point pressedAt
    property point hand
    property point from
    property var fromCells: null
    property rect box
    readonly property int edge: 40
    readonly property real mostPull: 1.5
    readonly property real edgeSpeed: 900
    readonly property real pull: {
        if (!drawing || !view)
            return 0
        const above = Math.max(0, Math.min(edge, pressedAt.y)) - hand.y
        const below = hand.y - view.flick.height + Math.max(0, Math.min(edge, view.flick.height - pressedAt.y))
        return above > 0 ? -Math.min(mostPull, above / edge) : below > 0 ? Math.min(mostPull, below / edge) : 0
    }
    signal began(int modifiers)
    signal stretched(rect cells, int across, bool rightward, bool downward)
    signal ended()

    function arm(over: CellsView, scene: point): void {
        view = over
        armed = false
        if (!over)
            return
        pressedAt = over.flick.mapFromItem(null, scene)
        from = Qt.point(over.flick.contentX + pressedAt.x, over.flick.contentY + pressedAt.y)
        fromCells = over.cellsAt(from.x, from.y)
        armed = fromCells !== null
    }
    function cancel(): void {
        armed = false
        drawing = false
    }
    function begin(modifiers: int): void {
        hand = pressedAt
        box = Qt.rect(from.x, from.y, 0, 0)
        drawing = true
        began(modifiers)
        follow()
    }
    function end(): void {
        const drew = drawing
        cancel()
        if (drew)
            ended()
    }
    function follow(): void {
        if (!drawing || !view)
            return
        const flick = view.flick
        hand = flick.mapFromItem(null, hold.centroid.scenePosition)
        const to = Qt.point(flick.contentX + Math.max(0, Math.min(hand.x, flick.width)),
                            flick.contentY + Math.max(0, Math.min(hand.y, flick.height)))
        box = Qt.rect(Math.min(from.x, to.x), Math.min(from.y, to.y), Math.abs(to.x - from.x), Math.abs(to.y - from.y))
        const toCells = view.cellsAt(to.x, to.y)
        if (!toCells)
            return
        const rightward = to.x >= from.x
        const downward = to.y >= from.y
        const left = rightward ? fromCells.first.x : toCells.first.x
        const right = rightward ? toCells.last.x : fromCells.last.x
        const top = downward ? fromCells.first.y : toCells.first.y
        const bottom = downward ? toCells.last.y : fromCells.last.y
        stretched(Qt.rect(left, top, right - left + 1, bottom - top + 1), view.across, rightward, downward)
    }

    PointHandler { onActiveChanged: if (!active) draw.armed = false }
    DragHandler {
        id: hold
        target: null
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        enabled: active || draw.armed
        onActiveChanged: {
            if (active)
                draw.begin(centroid.modifiers)
            else
                draw.end()
        }
        onCentroidChanged: draw.follow()
    }
    Connections {
        target: draw.view?.flick ?? null
        enabled: draw.drawing
        function onContentYChanged(): void { draw.follow() }
    }
    Glide {
        id: bounds
        flickable: draw.view?.flick ?? null
    }
    FrameAnimation {
        running: draw.pull !== 0
        onTriggered: {
            const flick = draw.view.flick
            flick.contentY = bounds.within(flick.contentY + draw.pull * draw.edgeSpeed * frameTime)
        }
    }

    RoundedBox {
        parent: draw.view?.flick.contentItem ?? null
        z: 1
        visible: draw.drawing
        x: draw.box.x
        y: draw.box.y
        width: draw.box.width
        height: draw.box.height
        radius: Math.min(Tokens.small / 2, width / 2, height / 2)
        color: Theme.alpha(Theme.accent, Tokens.dropTint)
        border.width: Tokens.dropEdge
        border.color: Theme.alpha(Theme.accent, Tokens.dropEdgeAlpha)
    }
}
