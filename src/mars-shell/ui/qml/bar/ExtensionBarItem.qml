pragma ComponentBehavior: Bound
import QtQuick

Loader {
    id: item

    required property string key
    readonly property var extension: (installed.data.installed ?? []).find(each => each.surface === key) ?? null
    readonly property var parts: extension?.parts ?? []
    readonly property var barPart: parts.find(part => part.layer === "bar") ?? null
    readonly property var hungFromIt: parts.filter(part => part.layer !== "bar").map(part => part.surface)

    active: barPart !== null
    source: active ? Shell.fileUrl(barPart.file) : ""
    onStatusChanged: {
        if (status === Loader.Error)
            Shell.log(`${key}: its bar item couldn't be loaded (the QML warning above says why)`)
    }

    Topic { id: installed; name: "ext" }
}
