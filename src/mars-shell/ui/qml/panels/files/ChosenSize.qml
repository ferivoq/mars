pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: chosenSize

    required property FileBrowser browser
    readonly property int mostFolders: 20
    readonly property list<var> chosenFolders: browser.chosenFiles.filter(row => row.kind === "folder")
    readonly property list<var> rows: chosenFolders.length === 0 || chosenFolders.length > mostFolders ? browser.chosenFiles
        : browser.chosenFiles.filter(row => !chosenFolders.some(folder => folder.path !== row.path && Shell.pathWithin(row.path, folder.path)))
    readonly property list<string> folders: rows.filter(row => row.kind === "folder").map(row => browser.measurable(row))
    readonly property bool measurable: folders.length <= mostFolders && folders.every(path => path !== "")
    readonly property real filesBytes: rows.reduce((sum, row) => sum + (row.size ?? 0), 0)
    readonly property string text: {
        if (folders.length === 0)
            return filesBytes > 0 ? Format.bytes(filesBytes) : ""
        const sizes = []
        for (let at = 0; at < measures.count; at++)
            sizes.push(measures.objectAt(at) as FolderSize)
        if (!measurable || sizes.length !== folders.length || !sizes.every(size => size?.measured === true))
            return ""
        return Format.measured(sizes.reduce((sum, size) => sum + size.bytes, filesBytes), sizes.some(size => size.partial))
    }
    readonly property Instantiator measures: Instantiator {
        model: chosenSize.measurable ? chosenSize.folders.length : 0
        delegate: FolderSize {
            required property int index
            folder: chosenSize.folders[index] ?? ""
        }
    }
}
