pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: hands

    required property Item surface

    Drive {
        id: drive
        main: ({ panels: { app: { contentItem: hands.surface, window: hands.surface.Window.window } } })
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
