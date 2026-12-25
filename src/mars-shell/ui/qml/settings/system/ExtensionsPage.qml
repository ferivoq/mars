pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property int searchedAbove: 10
    readonly property bool seen: OnScreen.shown
    property bool known: false
    property var extensions: []
    property var devices: []
    property var bluetooth: ({})
    property var statuses: ({})
    readonly property list<string> installed: extensions.map(extension => extension.package ?? "")
    readonly property bool bluetoothOff: bluetooth.on === false && bluetooth.switchable === true
    readonly property var offers: known && bluetooth.on ? offered() : []
    readonly property bool searchable: extensions.length > searchedAbove
    readonly property list<string> words: searchable ? query.text.toLowerCase().split(/\s+/).filter(word => word !== "") : []
    readonly property var sorted: inOrder()
    readonly property list<string> found: sorted.filter(extension => matches(extension)).map(extension => extension.id)
    readonly property bool offersShown: offers.length > 0 && words.length === 0
    readonly property bool resting: accordion.opened === ""

    function named(id: string): var {
        return extensions.find(extension => extension.id === id)
            ?? { id: id, package: "", name: "", summary: "", line: "", devices: "", on: false, parts: [], uses: {} }
    }
    function keepDevices(): void {
        if (devicesTopic.ready)
            devices = devicesTopic.list.filter(device => device.group === "mine")
    }
    function ownDevices(id: string): var {
        return devices.filter(device => device.product?.extension === id)
    }
    function offered(): var {
        const missing = devices.filter(device => (device.product?.extension ?? "") !== "" && !extensions.some(extension => extension.id === device.product.extension))
        return missing.filter((device, at) => missing.findIndex(other => other.product.extension === device.product.extension) === at)
    }
    function storeName(id: string): string {
        return storeTopic.list.find(app => app.package === `mars-ext-${id}`)?.name ?? ""
    }
    function comesFirst(extension: var): bool {
        const reported = statuses[extension.id]
        return extension.on === true && (reported?.stopped === true || reported?.line?.needs_you === true)
    }
    function inOrder(): var {
        return extensions.slice().sort((one, other) => Number(comesFirst(other)) - Number(comesFirst(one))
                                                       || (one.name ?? one.id).localeCompare(other.name ?? other.id))
    }
    function matches(extension: var): bool {
        const names = ownDevices(extension.id).map(device => device.name).join(" ")
        const text = `${extension.name} ${extension.line ?? ""} ${extension.devices ?? ""} ${extension.summary ?? ""} ${names}`.toLowerCase()
        return words.every(word => text.includes(word))
    }
    function sameRows(): bool {
        const shown = Array.from({ length: order.count }, (_, at) => order.get(at).key)
        return shown.length === found.length && shown.every(key => found.includes(key))
    }
    function closeWhatLeft(): void {
        if (resting || found.includes(accordion.opened))
            return
        accordion.opened = ""
        accordion.openedRow = null
    }
    function follow(): void {
        closeWhatLeft()
        if (!resting && sameRows())
            return
        order.follow(found)
    }

    listShown: known
    onFoundChanged: Qt.callLater(follow)
    onRestingChanged: Qt.callLater(follow)
    Component.onCompleted: follow()

    KeyOrder { id: order }
    Topic {
        name: page.seen || jobs.busy ? "ext" : ""
        onChanged: {
            if (!ready)
                return
            page.extensions = data.installed ?? []
            page.known = true
        }
    }
    Topic {
        name: page.seen ? "ext.status" : ""
        onChanged: if (ready) page.statuses = data
    }
    Topic {
        name: page.seen ? "bluetooth" : ""
        onChanged: if (ready) page.bluetooth = data
    }
    Topic {
        id: devicesTopic
        name: page.seen ? "bluetooth.devices" : ""
        onListChanged: Qt.callLater(page.keepDevices)
        onChanged: Qt.callLater(page.keepDevices)
    }
    Topic { id: storeTopic; name: page.seen && page.offers.length > 0 ? "store.extensions" : "" }
    Topic { id: internetTopic; name: page.seen && page.offers.length > 0 ? "internet" : "" }
    ExtensionUses { id: uses }
    RowAccordion {
        id: accordion
        box: page.scroller
    }
    aside: [
        Menu { id: menu },
        ExtensionJobs {
            id: jobs
            menu: menu
            shown: page.seen
            needed: page.seen && (page.offers.length > 0 || !page.resting)
            installed: page.installed
            names: page.extensions.map(extension => extension.name ?? extension.id ?? "")
            offered: page.offers.map(device => jobs.appOf(`mars-ext-${device.product.extension}`))
            onStarted: page.showFailure("", "")
            onFailed: problem => page.showFailure("ext.job", problem)
        }
    ]
    titleTrail: Button {
        objectName: "extensions.get"
        text: "Get Extensions"
        filled: true
        onClicked: page.run("store.open", { page: "extensions" }, null)
    }
    head: Field {
        id: query
        objectName: "extensions.search"
        width: parent.width
        visible: page.searchable
        height: visible ? implicitHeight : 0
        kind: "search"
        placeholder: "Search your extensions"
        onKeyPressed: event => {
            if (event.key === Qt.Key_Escape && query.text !== "") {
                query.clear()
                event.accepted = true
            }
        }
    }

    PageNote { visible: jobs.jobNotice !== ""; text: jobs.jobNotice }
    SettingsGroup {
        visible: page.offersShown || page.found.length > 0
        Repeater {
            model: page.offersShown ? page.offers.length : 0
            ExtensionOffer {
                required property int index
                device: page.offers[index] ?? ({})
                extensionName: page.storeName(extensionId)
                jobs: jobs
                offline: internetTopic.data.online === false
            }
        }
        Repeater {
            model: order
            ExtensionRow {
                id: ownRow
                required property string key
                required property int index
                transform: Resorted { item: ownRow; index: ownRow.index }
                extension: page.named(key)
                reported: page.statuses[key] ?? null
                devices: page.ownDevices(key)
                bluetoothOff: page.bluetoothOff
                host: page
                jobs: jobs
                accordion: accordion
                uses: uses
                menu: menu
                seen: page.seen
            }
        }
    }
    EmptyState {
        visible: page.extensions.length === 0 && !page.offersShown
        glyph: Tokens.glyphExtensions
        heading: "No extensions yet"
        text: "They add controls for your devices and tools to the bar."
        actions: Button {
            kind: "primary"
            text: "Get Extensions"
            onClicked: page.run("store.open", { page: "extensions" }, null)
        }
    }
    EmptyState {
        visible: page.extensions.length > 0 && page.found.length === 0
        glyph: Tokens.glyphSearch
        heading: "None of yours match"
        text: "The Store may have it."
        actions: Button {
            kind: "primary"
            text: "Look in the Store"
            onClicked: page.run("store.open", { page: "extensions" }, null)
        }
    }
}
