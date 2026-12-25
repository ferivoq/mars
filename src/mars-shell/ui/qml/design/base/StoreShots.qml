pragma Singleton
import QtQuick

QtObject {
    id: storeShots

    property var landed: ({})
    readonly property bool unreached: Object.values(landed).some(landing => landing.unreached)

    function pathOf(url: string): string {
        return landed[url]?.path ?? ""
    }
    function failed(url: string): bool {
        return landed[url]?.failed ?? false
    }
    function fetchUnreached(): void {
        for (const url of Object.keys(landed)) {
            if (landed[url].unreached)
                fetch(url)
        }
    }
    function fetch(url: string): void {
        if (url === "" || pathOf(url) !== "")
            return
        Core.call("store.shot", { url: url }, (ok, reply) => {
            const landing = ok ? { path: reply.path } : { failed: true, unreached: reply.code === "unreachable" }
            storeShots.landed = Object.assign({}, storeShots.landed, { [url]: landing })
        })
    }
}
