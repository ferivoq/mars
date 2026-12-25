pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: hands

    required property Item surface

    readonly property var window: hands.surface.Window.window

    Drive {
        id: drive
        main: ({ panels: { app: { contentItem: hands.window?.contentItem ?? hands.surface, window: hands.window } } })
    }

    Topic {
        name: "core.front"
        onEvent: (name, data) => {
            const words = data?.words ?? []
            if (words[0] === "open" && words[1] === "apphands")
                drive.open(words.slice(2))
        }
    }
}
