pragma ComponentBehavior: Bound
import QtQuick

WallpaperTiles {
    id: grid

    required property var kept
    required property string current
    required property list<string> colours
    required property bool recolour
    required property real defaultStrength
    required property bool choosing
    required property InFlight pictureTry
    required property ScrollBox box
    required property bool steady
    required property var removeKept
    signal adding()
    signal dropped(string path)
    signal picked(string path)

    readonly property list<string> keptPaths: kept.map(picture => picture.path)

    function shownPaths(): list<string> {
        const paths = []
        for (let i = 0; i < shown.count; ++i)
            paths.push(shown.get(i).keptPath)
        return paths
    }
    function dropGone(): void {
        for (let i = shown.count - 1; i >= 0; --i)
            if (!keptPaths.includes(shown.get(i).keptPath))
                shown.remove(i)
    }
    function addNew(): void {
        const had = shownPaths()
        const added = kept.filter(picture => !had.includes(picture.path))
        for (const picture of added.reverse())
            shown.insert(0, { keptPath: picture.path, keptName: picture.name ?? "" })
    }
    function followOrder(): void {
        const order = shownPaths()
        for (let at = 0; at < keptPaths.length; ++at) {
            const from = order.indexOf(keptPaths[at])
            if (from === at)
                continue
            shown.move(from, at, 1)
            order.splice(at, 0, order.splice(from, 1)[0])
        }
    }
    function renamed(): void {
        for (let i = 0; i < shown.count; ++i) {
            const name = kept.find(picture => picture.path === shown.get(i).keptPath)?.name ?? ""
            if (shown.get(i).keptName !== name)
                shown.setProperty(i, "keptName", name)
        }
    }
    function sync(): void {
        dropGone()
        renamed()
        addNew()
        if (!steady)
            followOrder()
    }
    onKeptChanged: sync()
    onSteadyChanged: if (!steady) followOrder()
    Component.onCompleted: sync()

    ListModel { id: shown }

    DropZone {
        width: grid.tileWidth
        height: grid.tileHeight
        glyph: Tokens.glyphPlus
        text: "Add picture"
        busy: grid.choosing
        onClicked: grid.adding()
        onDropped: path => grid.dropped(path)
    }

    Repeater {
        model: shown
        WallpaperTile {
            id: tile
            required property string keptPath
            required property string keptName
            readonly property bool wanted: grid.visible && nearness.near
            property bool seen: false
            onWantedChanged: if (wanted) seen = true
            Component.onCompleted: if (wanted) seen = true
            NearView {
                id: nearness
                box: grid.box
                item: tile
                ahead: Tokens.wallpaperSeenAhead
            }
            InFlight { id: removal }
            width: grid.tileWidth
            height: grid.tileHeight
            source: tile.seen && grid.visible ? Tokens.fileUrl(tile.keptPath) : ""
            colours: grid.colours
            recolour: grid.recolour
            strength: grid.defaultStrength
            name: tile.keptName
            chosen: "file:" + tile.keptPath === grid.current
            busy: grid.pictureTry.runsFor(tile.keptPath) || removal.running
            removable: true
            onPicked: grid.picked(tile.keptPath)
            onRemoved: removal.run(tile.keptPath, done => grid.removeKept(tile.keptPath, done))
        }
    }
}
