pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: keys

    required property FileBrowser browser
    readonly property var views: ({ [Qt.Key_1]: "list", [Qt.Key_2]: "grid", [Qt.Key_3]: "columns" })

    function handle(event: KeyEvent, across: int): bool {
        const control = event.modifiers & Qt.ControlModifier
        const shift = event.modifiers & Qt.ShiftModifier
        if (ListKeys.asksMenu(event)) {
            browser.menuAtCursor()
            return true
        }
        if (alongHistory(event))
            return true
        if (event.key === Qt.Key_Up && event.modifiers & Qt.AltModifier) {
            browser.goUp()
            return true
        }
        const arrowed = arrowStep(event, across)
        if (arrowed !== 0) {
            if (control && !shift)
                browser.roam(arrowed)
            else
                browser.step(arrowed, event.modifiers)
            return true
        }
        const tab = event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab
        const line = tab || (control && shift) ? 0 : ListKeys.step(event)
        if (line !== 0) {
            browser.step(line, event.modifiers)
            return true
        }
        return control ? withControl(event) : withoutControl(event)
    }

    function arrowStep(event: KeyEvent, across: int): int {
        const beside = across > 1 ? 1 : 0
        return { [Qt.Key_Up]: -across, [Qt.Key_Down]: across, [Qt.Key_Left]: -beside, [Qt.Key_Right]: beside }[event.key] ?? 0
    }

    function alongHistory(event: KeyEvent): bool {
        const alt = (event.modifiers & ~Qt.KeypadModifier) === Qt.AltModifier
        const back = event.key === Qt.Key_Back || (alt && event.key === Qt.Key_Left)
        const forward = event.key === Qt.Key_Forward || (alt && event.key === Qt.Key_Right)
        if (browser.jumping || !(back || forward))
            return false
        browser.history.go(back ? -1 : 1)
        return true
    }

    function anywhere(event: KeyEvent): bool {
        if (alongHistory(event))
            return true
        if (event.key === Qt.Key_L && event.modifiers === Qt.ControlModifier)
            browser.jumpFromHere()
        else if (event.key === Qt.Key_F2 && event.modifiers === Qt.NoModifier)
            browser.startRename()
        else
            return false
        return true
    }

    function withControl(event: KeyEvent): bool {
        const shift = event.modifiers & Qt.ShiftModifier
        if (views[event.key] !== undefined)
            browser.setView(views[event.key])
        else if (event.key === Qt.Key_Space)
            browser.toggleCursor()
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
            browser.acceptAsked()
        else if (event.key === Qt.Key_F)
            browser.jumpToSearch()
        else if (shift && event.key === Qt.Key_N)
            browser.newFolder()
        else if (shift && (event.key === Qt.Key_Period || event.key === Qt.Key_Greater))
            browser.showHidden(!browser.hiddenShown)
        else if (event.key === Qt.Key_A && browser.multiple)
            browser.chooseAll()
        else
            return false
        return true
    }

    function withoutControl(event: KeyEvent): bool {
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
            browser.open(browser.cursor)
        else if (event.key === Qt.Key_Delete)
            event.modifiers & Qt.ShiftModifier ? browser.askedToDelete(browser.chosen) : browser.trashChosen()
        else if (event.key === Qt.Key_Space)
            browser.quickLook()
        else
            return typing(event)
        return true
    }

    function typing(event: KeyEvent): bool {
        if (event.text === "~" || event.text === "/")
            browser.jump(event.text)
        else if (ListKeys.typedLetter(event) !== "")
            browser.typeAhead(event.text)
        else
            return false
        return true
    }
}
