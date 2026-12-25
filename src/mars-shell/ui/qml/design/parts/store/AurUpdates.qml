pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: section

    property list<var> updates
    property list<string> unread
    property bool checked: true
    property bool checking: false
    property list<string> chosen
    signal picked(list<string> bases)
    signal opened(Item line)

    readonly property bool someMarked: updates.some(waiting => (waiting.mark ?? "") !== "")

    function toggleAll(): void {
        picked(chosen.length === updates.length ? [] : updates.map(waiting => waiting.base))
    }
    function toggle(base: string): void {
        picked(chosen.includes(base) ? without(base) : together(base))
    }
    function needsOf(base: string): var {
        return updates.find(waiting => waiting.base === base)?.needs ?? []
    }
    function without(base: string): list<string> {
        return chosen.filter(other => other !== base && !needsOf(other).includes(base))
    }
    function together(base: string): list<string> {
        const wanted = [base, ...needsOf(base)]
        return chosen.concat(wanted.filter(other => !chosen.includes(other)))
    }
    function unreadWords(): string {
        if (unread.length === 0)
            return ""
        const named = Format.names(unread, unread.length)
        return unread.length === 1 ? `Couldn't read ${named}'s update` : `Couldn't read the updates of ${named}`
    }

    visible: updates.length > 0 || unread.length > 0 || !checked || checking
    spacing: Tokens.fieldGap

    Column {
        width: section.width
        visible: section.updates.length > 0
        topPadding: Tokens.controlGap
        spacing: Tokens.controlGap

        AurCheck {
            id: all
            most: section.width
            name: "From the AUR"
            detail: `${section.chosen.length} of ${section.updates.length} selected`
            chosen: section.chosen.length === section.updates.length
            partly: section.chosen.length > 0 && !all.chosen
            onToggled: section.toggleAll()
        }
        Txt {
            x: all.wordsX
            width: section.width - x
            role: "sub"
            wrapMode: Text.Wrap
            text: section.someMarked ? "Community packages that Mars doesn't check. Apps whose scripts changed aren't selected."
                                     : "Community packages that Mars doesn't check."
        }
        Hairline { width: section.width }
        Repeater {
            model: section.updates
            delegate: AurUpdateLine {
                id: line
                required property var modelData
                width: section.width
                waiting: modelData
                chosen: section.chosen.includes(modelData.base)
                onToggled: section.toggle(modelData.base)
                onOpened: section.opened(line)
            }
        }
    }
    Txt {
        width: section.width
        visible: text !== ""
        role: "caption"
        wrapMode: Text.Wrap
        text: section.unreadWords()
    }
    Row {
        visible: section.checking
        spacing: Tokens.controlGap

        Spinner {
            anchors.verticalCenter: parent.verticalCenter
            spinning: section.checking
        }
        Txt {
            anchors.verticalCenter: parent.verticalCenter
            role: "sub"
            text: "Checking the AUR…"
        }
    }
    Txt {
        width: section.width
        visible: !section.checked && !section.checking
        role: "caption"
        text: "Couldn't check the AUR"
    }
}
