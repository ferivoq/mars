import QtQuick

QtObject {
    readonly property var sound: [
        { control: "night_mode", title: "Night mode", note: "Turns loud sounds down and quiet ones up" }
    ]
    readonly property var system: [
        { control: "stack", title: "Stack mode", note: "Lets other nearby speakers of the same kind join and play along" },
        { control: "touch_lock", title: "Touch lock", note: "Turns the touch controls off" }
    ]
}
