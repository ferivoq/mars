pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: history

    required property FileBrowser browser
    readonly property bool canGoBack: places.canGoBack
    readonly property bool canGoForward: places.canGoForward
    property bool peeking: false
    property bool silent: false

    readonly property PlaceHistory places: PlaceHistory {}
    readonly property Connections watching: Connections {
        target: history.browser
        function onTargetChanged(): void { history.noteSoon() }
        function onElsewhereChanged(): void { history.noteSoon() }
        function onChosenChanged(): void { history.noteSoon() }
        function onChosenFilesChanged(): void { history.noteSoon() }
        function onQueryChanged(): void { history.noteSoon() }
        function onViewChanged(): void { history.noteSoon() }
    }

    function goBack(): void { go(-1) }
    function goForward(): void { go(1) }
    function go(by: int): void {
        if (peeking)
            return
        note()
        if (places.step(by))
            silently(() => history.browser.restore(history.places.current()))
    }

    function peekAt(path: string): void {
        note()
        peeking = true
        browser.goTo(path)
    }
    function endPeek(stays: bool): void {
        if (!peeking)
            return
        peeking = false
        if (stays)
            note()
        else
            silently(() => history.browser.restore(history.places.current()))
    }
    function unrecorded(change: var): void {
        note()
        silently(change)
    }
    function startOver(): void {
        peeking = false
        places.clear()
        note()
    }

    function noteSoon(): void { Qt.callLater(note) }
    function note(): void { put(true) }
    function put(moved: bool): void {
        if (silent || peeking || browser.drawing)
            return
        places.note(browser.place(), browser.chosenByStep(), moved)
    }
    function silently(change: var): void {
        const before = silent
        silent = true
        try {
            change()
        } finally {
            silent = before
        }
        put(false)
    }

    Component.onCompleted: noteSoon()
}
