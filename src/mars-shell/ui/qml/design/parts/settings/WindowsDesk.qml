pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: desk

    required property var wallpaper
    required property var scene

    readonly property list<string> names: ["Browser", "Notes", "Files", "Terminal"]
    readonly property string focusedName: "Terminal"
    readonly property real barHeight: desk.height * Tokens.deskBarShare
    readonly property real gap: desk.width * (Tokens.deskGaps[desk.scene.spacing] ?? 0)
    readonly property rect usable: Qt.rect(desk.gap, desk.barHeight + desk.gap, desk.width - 2 * desk.gap,
        desk.height - desk.barHeight - 2 * desk.gap)
    readonly property real columnShare: 0.6
    readonly property var floatingShares: ({
        Notes: Qt.rect(0.536, 0.133, 0.429, 0.5),
        Files: Qt.rect(0.339, 0.333, 0.464, 0.5),
        Terminal: Qt.rect(0.071, 0.2, 0.482, 0.533)
    })
    readonly property var tiled: {
        const half = (desk.usable.width - desk.gap) / 2
        const tall = (desk.usable.height - desk.gap) / 2
        const near = desk.usable.x
        const far = desk.usable.x + half + desk.gap
        const opensBefore = desk.scene.newWindow === "before"
        return {
            Terminal: Qt.rect(opensBefore ? far : near, desk.usable.y, half, desk.usable.height),
            Files: Qt.rect(opensBefore ? near : far, desk.usable.y, half, tall),
            Notes: Qt.rect(opensBefore ? near : far, desk.usable.y + tall + desk.gap, half, tall)
        }
    }
    readonly property var scrolled: {
        const column = desk.usable.width * desk.columnShare
        const focusedAt = desk.scene.focusedColumn === "centre" ? desk.usable.x + (desk.usable.width - column) / 2
            : desk.usable.x + desk.usable.width - column
        return {
            Notes: Qt.rect(focusedAt - column - desk.gap, desk.usable.y, column, desk.usable.height),
            Terminal: Qt.rect(focusedAt, desk.usable.y, column, desk.usable.height),
            Files: Qt.rect(focusedAt + column + desk.gap, desk.usable.y, column, desk.usable.height)
        }
    }
    readonly property var floated: {
        const spread = name => Qt.rect(desk.floatingShares[name].x * desk.width, desk.floatingShares[name].y * desk.height,
            desk.floatingShares[name].width * desk.width, desk.floatingShares[name].height * desk.height)
        return {
            Browser: desk.usable,
            Notes: spread("Notes"),
            Files: spread("Files"),
            Terminal: spread("Terminal")
        }
    }
    readonly property var laid: ({ tiling: desk.tiled, scrolling: desk.scrolled, floating: desk.floated })[desk.scene.layout] ?? desk.tiled

    implicitWidth: Tokens.deskWidth
    implicitHeight: Math.round(desk.width * Tokens.deskAspect)

    function isSolid(name: string): bool {
        return desk.scene.solidNames.some(app => app.toLowerCase() === name.toLowerCase())
    }

    WallpaperSample {
        id: backdrop
        anchors.fill: parent
        wallpaper: desk.wallpaper

        BarStrip {
            width: parent.width
            height: desk.barHeight
        }
        Item {
            anchors.fill: parent
            clip: true
            Repeater {
                model: desk.width > 0 ? desk.names : []
                DeskPane {
                    id: pane
                    required property string modelData
                    behind: backdrop.picture
                    name: pane.modelData
                    zoom: desk.width / Tokens.deskScreenWidth
                    place: desk.laid[pane.modelData] ?? desk.floated[pane.modelData]
                    shown: desk.laid[pane.modelData] !== undefined
                    corner: Tokens.deskCorners[desk.scene.corners] ?? 0
                    look: desk.scene.look
                    focused: pane.modelData === desk.focusedName
                    solid: desk.isSolid(pane.modelData)
                }
            }
        }
    }
}
