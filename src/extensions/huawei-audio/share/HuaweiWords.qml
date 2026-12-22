import QtQuick

QtObject {
    id: words

    property string noun: "earbuds"

    readonly property var gestures: ["double_tap", "triple_tap", "long_tap", "noise_cycle", "swipe"]
    readonly property var sound: [
        { control: "low_latency", title: "Low latency", note: "Cuts the delay between picture and sound in games and video" },
        { control: "sound_quality", title: "Prioritize sound quality", note: `Uses a higher quality codec; the connection may be less stable, and the ${words.noun} may need to reconnect before it takes effect` }
    ]
    readonly property var controls: [
        { control: "auto_pause", title: "Wear detection", note: "Pauses when you take an earbud out and resumes when you put it back" }
    ]
}
