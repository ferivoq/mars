pragma ComponentBehavior: Bound
import QtQuick

DragPointer {
    id: dragPeek

    required property FileBrowser browser
    property FileCarry over: null
    property bool cueing: false
    property bool waitsForMove: false
    property point restedAt

    function restOn(carry: FileCarry): void {
        if (carry.opening !== "")
            over = carry
        else if (over === carry)
            over = null
        else
            return
        begin()
    }
    function begin(): void {
        cueing = false
        restedAt = at
        if (over !== null && !waitsForMove)
            resting.restart()
        else
            resting.stop()
    }
    function cueOrOpen(): void {
        if (over === null)
            return
        if (!cueing) {
            cueing = true
            resting.restart()
            return
        }
        const folder = over.opening
        waitsForMove = true
        over = null
        browser.history.peekAt(folder)
    }
    function end(stays: bool): void {
        over = null
        waitsForMove = false
        browser.history.endPeek(stays)
    }

    enabled: browser.carries
    onOverChanged: if (over === null) begin()
    onAtChanged: {
        if (Math.hypot(at.x - restedAt.x, at.y - restedAt.y) <= Tokens.dropTremble)
            return
        waitsForMove = false
        begin()
    }
    onEnded: end(false)

    Timer {
        id: resting
        interval: dragPeek.cueing ? Tokens.dropCueMs : Tokens.dropRestMs
        onTriggered: dragPeek.cueOrOpen()
    }
}
