pragma ComponentBehavior: Bound
import QtQuick

WindowDialog {
    id: dialog

    required property var taken
    required property var run
    readonly property string ownLayout: "custom"
    property var catalog: []
    property string failure
    property var chosen: null
    property var letterRows: []
    property int lettersAsked: 0
    readonly property int chosenAt: placeOf(chosen)
    readonly property string query: search.text.trim().toLowerCase()
    readonly property var offered: catalog.filter(entry => !dialog.isTaken(entry) && dialog.matches(entry))
    signal picked(var layout)

    function same(entry: var, other: var): bool {
        return entry !== null && other !== null && entry.layout === other.layout && entry.variant === other.variant
    }
    function placeOf(entry: var): int {
        return offered.findIndex(other => dialog.same(other, entry))
    }
    function isTaken(entry: var): bool {
        return taken.some(layout => dialog.same(layout, entry))
    }
    function matches(entry: var): bool {
        return query === "" || entry.name.toLowerCase().includes(query) || entry.layout === query
    }
    function begin(): void {
        chosen = null
        search.clear()
        failure = ""
        open()
        if (catalog.length > 0) {
            chooseOffered()
            return
        }
        dialog.run("input.layouts", {}, (ok, reply) => {
            if (ok)
                dialog.catalog = (reply.layouts ?? []).filter(entry => entry.layout !== dialog.ownLayout)
            else
                dialog.failure = Format.failure(reply)
        })
    }
    function choose(entry: var): void {
        chosen = entry
        const asked = ++lettersAsked
        if (entry === null)
            return
        Core.call("input.letters", { layout: entry.layout, variant: entry.variant }, (ok, reply) => {
            if (asked === dialog.lettersAsked)
                dialog.letterRows = ok ? reply.rows : []
        })
    }
    function chooseOffered(): void {
        const at = placeOf(chosen)
        if (at < 0)
            choose(offered[0] ?? null)
        if (offered.length > 0)
            offeredList.reveal(Math.max(0, at))
    }
    function step(by: int): void {
        const at = placeOf(chosen) + by
        if (at < 0 || at >= offered.length)
            return
        choose(offered[at])
        offeredList.reveal(at)
    }
    function add(): void {
        if (chosen === null)
            return
        close()
        picked({ layout: chosen.layout, variant: chosen.variant })
    }
    onOfferedChanged: if (isOpen) chooseOffered()

    objectName: "input.addLayout"
    title: "Add a layout"
    firstFocus: search
    buttons: [
        Button {
            text: "Cancel"
            filled: true
            onClicked: dialog.dismiss()
        },
        Button {
            kind: "primary"
            text: "Add"
            enabled: dialog.chosen !== null
            onClicked: dialog.add()
        }
    ]

    Field {
        id: search
        objectName: "input.addLayout.search"
        width: parent.width
        kind: "search"
        placeholder: "Search languages and layouts"
        onAccepted: dialog.add()
        onKeyPressed: event => {
            if (event.key !== Qt.Key_Down && event.key !== Qt.Key_Up)
                return
            dialog.step(event.key === Qt.Key_Down ? 1 : -1)
            event.accepted = true
        }
    }
    ScrollList {
        id: offeredList
        width: parent.width
        height: Tokens.shortPickListHeight
        model: dialog.offered
        delegate: PickRow {
            id: layoutRow
            required property var modelData
            required property int index
            width: offeredList.width - offeredList.indicatorRoom
            glyphLead: true
            selected: layoutRow.index === dialog.chosenAt
            lead: ({ glyph: Tokens.glyphKeyboard })
            title: layoutRow.modelData.name
            sub: layoutRow.modelData.variant !== "" ? `${layoutRow.modelData.layout} · ${layoutRow.modelData.variant}` : layoutRow.modelData.layout
            onClicked: dialog.choose(layoutRow.modelData)
        }
    }
    KeyLetters {
        width: parent.width
        visible: dialog.chosen !== null && dialog.letterRows.length > 0
        rows: dialog.letterRows
    }
    Txt {
        width: parent.width
        visible: (dialog.catalog.length > 0 && dialog.offered.length === 0) || dialog.failure !== ""
        role: "meta"
        wrapMode: Text.Wrap
        text: dialog.failure !== "" ? dialog.failure : "No layouts match"
    }
}
