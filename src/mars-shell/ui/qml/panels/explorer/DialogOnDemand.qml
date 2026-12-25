pragma ComponentBehavior: Bound
import QtQuick

Loader {
    id: slot

    required property string file
    required property var given
    readonly property bool isOpen: (item as WindowDialog)?.isOpen ?? false

    function made(): var {
        if (item === null)
            setSource(Qt.resolvedUrl(file), given)
        return item
    }
}
