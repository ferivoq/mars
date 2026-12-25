pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: tuning

    required property AccessoryState sony

    readonly property var bands: sony.control("eq_bands") ?? []

    spacing: Kit.tokens.groupGap

    AccessoryChoices {
        width: parent.width
        accessory: tuning.sony
        control: "eq"
        choice: tuning.sony.control("eq")
    }

    AccessorySection {
        heading: "Bands"
        visible: tuning.bands.length > 0
        Repeater {
            model: tuning.bands.length
            AccessoryLevel {
                required property int index
                readonly property var band: tuning.bands[index] ?? null
                accessory: tuning.sony
                control: band?.control ?? ""
                level: band
                title: band?.name ?? ""
                ends: ["−", "+"]
                middle: "0"
            }
        }
    }
}
