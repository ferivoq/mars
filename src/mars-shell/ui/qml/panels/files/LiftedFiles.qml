pragma ComponentBehavior: Bound
import QtQuick

FileDrag {
    id: liftedFiles

    required property FileBrowser browser
    property bool flying: false
    property bool packed: false
    property list<string> carried: []

    function lift(file: var): void {
        if (flying)
            return
        const chosen = browser.isChosen(file.path)
        packed = browser.inArchive && file.path.startsWith(browser.archive.path + "/")
        paths = chosen ? browser.chosen : [file.path]
        carried = paths
        files = [file].concat(chosen ? browser.chosenFiles.filter(row => row.path !== file.path) : [])
        lifted = true
    }
    function holds(folder: string): bool { return flying && carried.some(path => Shell.pathWithin(folder, path)) }
    function letGo(): void {
        lifted = false
        paths = []
        files = []
    }

    count: paths.length
    Drag.supportedActions: packed ? Qt.CopyAction : Qt.CopyAction | Qt.MoveAction | Qt.LinkAction
    Drag.proposedAction: packed ? Qt.CopyAction : Qt.LinkAction
    Drag.onDragStarted: flying = true
    Drag.onDragFinished: {
        flying = false
        letGo()
        browser.dragPeek.end(false)
    }
}
