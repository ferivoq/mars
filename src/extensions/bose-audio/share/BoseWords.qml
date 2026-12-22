import QtQuick

QtObject {
    readonly property var noise: [
        { control: "noise_cancelling", title: "Noise cancellation", note: "Quiets the sound around you" }
    ]
    readonly property var general: [
        { control: "multipoint", title: "Multipoint", note: "Stays connected to two devices at once" },
        { control: "voice_prompts", title: "Voice prompts", note: "Says the battery level and the connected device when you switch on" }
    ]
    readonly property var bands: [
        { control: "eq_bass", title: "Bass" },
        { control: "eq_mid", title: "Mid" },
        { control: "eq_treble", title: "Treble" }
    ]
}
