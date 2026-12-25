pragma ComponentBehavior: Bound
import QtQuick

Topic {
    id: folderSize

    property string folder: ""
    readonly property bool measured: data.done === true && data.bytes !== undefined
    readonly property bool partial: data.partial === true
    readonly property real bytes: data.bytes ?? 0
    readonly property string text: data.bytes === undefined ? "" : Format.measured(bytes, partial || !measured)

    name: folder === "" ? "" : `props.folder_size/${Core.segment(folder)}`
}
