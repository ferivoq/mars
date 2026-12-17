pragma ComponentBehavior: Bound
import QtQuick

Loader {
    id: item

    required property string key
    readonly property var extension: (installed.data.installed ?? []).find(each => each.surface === key) ?? null

    active: extension !== null && extension.bar !== null
    source: active ? Shell.fileUrl(extension.bar.file) : ""
    onStatusChanged: {
        if (status === Loader.Error)
            Shell.log(`${key}: its bar item couldn't be loaded (the QML warning above says why)`)
    }

    Topic { id: installed; name: "ext" }
}
