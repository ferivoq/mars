import QtQuick

QtObject {
    readonly property var noise: [
        { control: "adaptive_anc", title: "Adaptive noise cancellation", note: "Sets the strength from the noise around you" },
        { control: "vocal_mode", title: "Vocal mode", note: "Lets voices through and holds back other sounds" },
        { control: "wind_noise", title: "Wind noise reduction", note: "Cuts the rumble of wind on the microphones" }
    ]
    readonly property var controls: [
        { control: "touch_tone", title: "Touch tone", note: "Plays a sound when you tap a control" },
        { control: "wear_detection", title: "Wearing detection", note: "Pauses when you take an earbud out and plays when you put it back" },
        { control: "wearing_tone", title: "Wearing tone", note: "Plays a sound when you put an earbud in" }
    ]
}
