pragma ComponentBehavior: Bound
import QtQuick

ActionLine {
    id: status

    required property Topic store
    readonly property bool unavailable: store.data.backend === "failed"
    readonly property bool cached: store.data.catalog?.ready === true
    readonly property bool offline: store.data.online === false
    readonly property bool refreshing: store.data.catalog?.refreshing === true
    readonly property int retryMs: store.data.catalog?.retry_ms ?? 0
    readonly property bool mapped: OnScreen.shown

    visible: store.ready && (unavailable || store.data.catalog?.failed === true || loading.shown || (refreshing && offline))
    glyph: refreshing ? Tokens.glyphRefresh : offline ? Tokens.glyphOffline : Tokens.glyphError
    text: refreshing ? "Getting the app catalog…"
        : unavailable ? "The Store couldn't start."
        : offline ? (cached ? "Offline · showing the saved catalog" : "Connect to the internet to get the app catalog.")
        : cached ? "Couldn't update the catalog. Showing the saved copy."
        : "Couldn't load the app catalog."
    action: refreshing ? "" : "Try again"
    onActed: Core.call("store.catalog", {}, Core.logged("store: retry the catalog"))

    Pending { id: loading; active: status.refreshing && !status.cached }
    Timer {
        interval: status.retryMs
        running: status.mapped && !Core.stale && status.retryMs > 0
        onTriggered: Core.call("store.catalog", { retry_ms: status.retryMs }, Core.logged("store: retry the catalog"))
    }
}
