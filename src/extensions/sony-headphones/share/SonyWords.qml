import QtQuick

QtObject {
    readonly property var ambient: [
        { control: "focus_on_voice", title: "Focus on voice", note: "Lets voices through while filtering other noise" }
    ]
    readonly property var speech: [
        { control: "speak_to_chat", title: "Speak-to-Chat", note: "Pauses media and lets sound in when you start talking" }
    ]
    readonly property var sound: [
        { control: "upscaling", title: "DSEE", note: "Restores detail lost in compressed music" }
    ]
    readonly property var controls: [
        { control: "touch_controls", title: "Touch sensor controls", note: "Controls music and calls by touching the headphones" },
        { control: "pause_when_taken_off", title: "Pause when taken off", note: "Pauses music when you take the headphones off" },
        { control: "capture_voice", title: "Capture voice during calls", note: "Lets you hear your own voice on calls" }
    ]
    readonly property var system: [
        { control: "voice_guidance", title: "Voice guidance", note: "Spoken messages about power and connection" }
    ]
}
