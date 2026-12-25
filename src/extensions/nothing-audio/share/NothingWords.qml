import QtQuick

QtObject {
    readonly property var sound: [
        { control: "bass", title: "Ultra Bass", note: "Adds depth to low sounds" },
        { control: "low_latency", title: "Low lag mode", note: "Cuts the delay between picture and sound, for games" }
    ]
    readonly property var controls: [
        { control: "in_ear", title: "In-ear detection", note: "Pauses when you take an earbud out and plays when you put it back" }
    ]
    readonly property var sides: [
        { control: "ring_left", key: "left", title: "Ring left earbud" },
        { control: "ring_right", key: "right", title: "Ring right earbud" }
    ]
}
