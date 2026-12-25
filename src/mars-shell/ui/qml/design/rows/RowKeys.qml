pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: keys

    required property RoundedBox around
    required property string label
    signal activated()

    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: label
    Accessible.onPressAction: keys.activated()
    Keys.onPressed: event => {
        if (!ListKeys.activates(event))
            return
        event.accepted = true
        keys.activated()
    }

    FocusRing {
        parent: keys.around.parent
        visible: keys.activeFocus
        around: keys.around
        cornerRadius: keys.around.topLeftRadius
        z: 1
    }
}
