pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: tuning

    required property AccessoryState marshall

    readonly property var slot: marshall.control("eq_slot")
    readonly property var preset: marshall.control("eq")
    readonly property var bands: marshall.control("eq_bands") ?? []

    spacing: Kit.tokens.groupGap

    Column {
        width: parent.width
        visible: !!tuning.slot
        Header {
            first: true
            text: "Slot"
        }
        AccessoryChoices {
            width: parent.width
            accessory: tuning.marshall
            control: "eq_slot"
            choice: tuning.slot
        }
    }

    Column {
        width: parent.width
        visible: !!tuning.preset
        Header {
            first: true
            text: "Preset"
        }
        AccessoryChoices {
            width: parent.width
            accessory: tuning.marshall
            control: "eq"
            choice: tuning.preset
        }
    }

    AccessorySection {
        heading: "Custom"
        visible: tuning.bands.length > 0
        Repeater {
            model: tuning.bands.length
            AccessoryLevel {
                required property int index
                readonly property var band: tuning.bands[index] ?? null
                accessory: tuning.marshall
                control: band?.control ?? ""
                level: band
                title: band?.name ?? ""
                ends: ["Less", "More"]
                reading: "number"
            }
        }
    }
}
