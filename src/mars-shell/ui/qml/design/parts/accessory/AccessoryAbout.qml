pragma ComponentBehavior: Bound
import QtQuick

AccessorySection {
    id: section

    required property AccessoryState accessory

    heading: "About"
    visible: accessory.about.length > 0

    Repeater {
        model: section.accessory.about
        SettingsRow {
            required property var modelData
            objectName: section.accessory.objectPrefix + ".about." + modelData.key
            title: modelData.name
            value: modelData.value
        }
    }
}
