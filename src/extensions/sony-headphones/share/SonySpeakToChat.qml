pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: chat

    required property AccessoryState sony

    readonly property var sensitivity: sony.control("speak_to_chat_sensitivity")
    readonly property var timeout: sony.control("speak_to_chat_timeout")

    Header {
        first: true
        visible: !!chat.sensitivity
        text: "Voice detection sensitivity"
    }
    AccessoryChoices {
        width: parent.width
        accessory: chat.sony
        control: "speak_to_chat_sensitivity"
        choice: chat.sensitivity
    }
    Header {
        first: !chat.sensitivity
        visible: !!chat.timeout
        text: "Time before it ends"
    }
    AccessoryChoices {
        width: parent.width
        accessory: chat.sony
        control: "speak_to_chat_timeout"
        choice: chat.timeout
    }
}
