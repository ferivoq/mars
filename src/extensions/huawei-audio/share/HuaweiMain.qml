pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: main

    required property AccessoryState earbuds
    signal opened(string key)

    readonly property var menus: earbuds.control("menus") ?? ({})
    readonly property var equalizer: menus.eq ?? null

    function chosenNames(menu: var): string {
        const names = (menu?.parts ?? []).map(part => main.earbuds.chosenName(part))
        return names.filter((name, at) => name !== "" && names.indexOf(name) === at).join(" · ")
    }

    spacing: Kit.tokens.groupGap

    HuaweiWords {
        id: words
        noun: main.earbuds.noun
    }

    AccessoryHeader { accessory: main.earbuds }

    HuaweiNoise {
        earbuds: main.earbuds
        onOpened: key => main.opened(key)
    }

    AccessorySection {
        heading: "Sound"
        visible: !!main.equalizer || main.earbuds.reports(words.sound)
        SettingsRow {
            objectName: "huawei.eq"
            visible: !!main.equalizer
            size: "tall"
            title: "Equalizer"
            sub: main.chosenNames(main.equalizer)
            chevron: true
            clickable: true
            onClicked: main.opened("eq")
        }
        AccessorySwitches {
            accessory: main.earbuds
            rows: words.sound
        }
    }

    AccessorySection {
        heading: "Controls"
        visible: words.gestures.some(key => !!main.menus[key]) || main.earbuds.reports(words.controls)
        Repeater {
            model: words.gestures
            SettingsRow {
                required property string modelData
                readonly property var menu: main.menus[modelData] ?? null
                objectName: "huawei." + modelData
                visible: !!menu
                size: "tall"
                title: menu?.name ?? ""
                sub: main.chosenNames(menu)
                chevron: true
                clickable: true
                onClicked: main.opened(modelData)
            }
        }
        AccessorySwitches {
            accessory: main.earbuds
            rows: words.controls
        }
    }

    AccessoryAbout { accessory: main.earbuds }
}
