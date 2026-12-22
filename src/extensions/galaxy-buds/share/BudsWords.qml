import QtQuick

QtObject {
    readonly property var sides: [
        { key: "left", name: "Left earbud" },
        { key: "right", name: "Right earbud" }
    ]
    readonly property var noise: [
        { control: "voice_detect", title: "Voice detect", note: "Switches to ambient sound while you speak" },
        { control: "siren_detect", title: "Siren detect", note: "Switches to ambient sound when a siren is heard" },
        { control: "noise_with_one_earbud", title: "Noise controls with one earbud", note: "Keeps noise canceling and ambient sound on while you wear one earbud" }
    ]
    readonly property var sound: [
        { control: "adjust_sound_to_fit", title: "Adjust sound to fit", note: "Tunes the sound to the shape of your ears and how the earbuds sit" }
    ]
    readonly property var controls: [
        { control: "media_controls", title: "Media controls", note: "Pinch to play, pause or skip, and swipe to change the volume" },
        { control: "answer_calls", title: "Answer call or end call", note: "Pinch an earbud" },
        { control: "decline_calls", title: "Decline call", note: "Pinch and hold an earbud" }
    ]
    readonly property var advanced: [
        { control: "pause_media", title: "Pause and resume media", note: "Pauses when you take an earbud out and resumes when you put it back" },
        { control: "in_ear_calls", title: "In-ear detection for calls", note: "Sends calls to the earbuds only while you wear them" }
    ]
}
