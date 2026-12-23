pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: changes

    property string commit
    required property list<var> files
    property list<var> alsoBuilds

    readonly property int keyStep: 40
    readonly property bool scrolls: lines.contentHeight > lines.height

    function fileWords(file: var, isNew: bool): string {
        const change = file.state === "added" ? "new file"
                     : file.state === "removed" ? "removed"
                     : file.state === "whole" && !isNew ? "the whole file, it can't be compared with your version" : ""
        const root = file.state !== "removed" && file.name.endsWith(".install") ? "runs as root" : ""
        return [file.name, change, root].filter(words => words !== "").join(", ")
    }
    function linesOf(file: var, isNew: bool): list<var> {
        const heading = [{ kind: "file", text: fileWords(file, isNew) }]
        const changed = file.lines.map(text => ({ kind: text.charAt(0), text: text }))
        const cut = file.cut > 0 ? [{ kind: "cut", text: `and ${Format.count(file.cut, "more line", "more lines")}` }] : []
        return heading.concat(changed, cut)
    }
    function shownLines(): list<var> {
        let shown = linesOfFiles(files, false)
        for (const also of alsoBuilds)
            shown = shown.concat(headingOf(also), linesOfFiles(also.files, also.update !== true))
        return shown
    }
    function linesOfFiles(changed: list<var>, isNew: bool): list<var> {
        let shown = []
        for (const file of changed)
            shown = shown.concat(linesOf(file, isNew))
        return shown
    }
    function headingOf(also: var): list<var> {
        return [{ kind: "package", text: `Also builds ${also.base}` }, { kind: "commit", text: `commit ${also.commit}` }]
    }
    function lineInk(kind: string): color {
        switch (kind) {
        case "package": return Theme.fg
        case "+": return Theme.green
        case "-": return Theme.red
        case "@":
        case "commit":
        case "cut": return Theme.alpha(Theme.fg, Tokens.tertiaryAlpha)
        }
        return Theme.alpha(Theme.fg, Tokens.secondaryAlpha)
    }
    function keyTravel(key: int): real {
        switch (key) {
        case Qt.Key_Down: return keyStep
        case Qt.Key_Up: return -keyStep
        case Qt.Key_PageDown: return lines.height
        case Qt.Key_PageUp: return -lines.height
        }
        return 0
    }

    spacing: Tokens.controlGap

    Item {
        width: changes.width
        implicitHeight: card.implicitHeight
        activeFocusOnTab: changes.scrolls
        Keys.onPressed: event => {
            const travel = changes.keyTravel(event.key)
            if (travel === 0)
                return
            event.accepted = true
            lines.scrollBy(travel)
        }
        Accessible.role: Accessible.Document
        Accessible.name: "What changed"

        InsetCard {
            id: card
            width: parent.width

            ScrollList {
                id: lines
                width: parent.width
                height: Math.min(contentHeight, Tokens.storeSheetScroll)
                enabled: changes.scrolls
                model: changes.shownLines()
                delegate: Txt {
                    required property int index
                    required property var modelData
                    readonly property bool names: ["file", "package"].includes(modelData.kind)
                    width: lines.width - lines.indicatorRoom
                    topPadding: names && index > 0 ? Tokens.gap : 0
                    bottomPadding: names ? Tokens.controlGap : 0
                    role: names ? "header" : "sub"
                    mono: !names
                    wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                    color: changes.lineInk(modelData.kind)
                    text: modelData.text
                }
            }
        }
        FocusRing {
            visible: parent.activeFocus
            around: card
            cornerRadius: card.Concentric.largest
        }
    }
    BuiltCommit {
        width: changes.width
        commit: changes.commit
    }
}
