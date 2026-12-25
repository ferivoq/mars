pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: line

    required property var waiting
    property bool chosen: false
    property bool open: false
    signal toggled()
    signal opened()

    readonly property list<string> newPackages: (waiting.also_builds ?? []).filter(also => also.update !== true).map(also => also.base)

    spacing: Tokens.controlGap

    Item {
        width: line.width
        implicitHeight: check.implicitHeight

        AurCheck {
            id: check
            most: Math.max(0, fold.x - Tokens.storeGap)
            name: line.waiting.name
            detail: `${line.waiting.from} → ${line.waiting.to}`
            mark: line.waiting.mark ?? ""
            chosen: line.chosen
            onToggled: line.toggled()
        }
        DisclosureLine {
            id: fold
            x: parent.width - width
            anchors.verticalCenter: parent.verticalCenter
            text: "What changed"
            open: line.open
            onToggled: {
                line.open = !line.open
                if (line.open)
                    line.opened()
            }
            Accessible.role: Accessible.Button
            Accessible.name: `What changed in ${line.waiting.name}`
            Accessible.onPressAction: fold.toggled()
        }
    }
    Txt {
        x: check.wordsX
        width: line.width - x
        visible: line.newPackages.length > 0
        role: "caption"
        wrapMode: Text.Wrap
        text: `Also builds ${line.newPackages.join(", ")}`
    }
    Reveal {
        id: reveal
        vertical: true
        keepRoom: false
        open: line.open

        Loader {
            width: line.width
            active: reveal.visible
            sourceComponent: ScriptChanges {
                commit: line.waiting.commit
                files: line.waiting.files
                alsoBuilds: line.waiting.also_builds ?? []
            }
        }
    }
}
