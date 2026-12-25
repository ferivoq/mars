pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    required property var columns
    required property var valueFor
    required property var optionsFor
    required property var act
    required property Menu menu

    trail: Component {
        Row {
            Repeater {
                model: row.columns
                ColumnPick {
                    required property var modelData
                    objectName: `${row.objectName}.${modelData.key}`
                    name: modelData.title === "" ? row.title : `${row.title}, ${modelData.title}`
                    menu: row.menu
                    inEffect: row.valueFor(modelData.key)
                    optionsFor: row.optionsFor
                    act: (picked, done) => row.act(modelData.key, picked, done)
                }
            }
        }
    }
}
