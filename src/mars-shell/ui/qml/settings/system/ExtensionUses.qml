pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: uses

    readonly property var windows: ({ glyph: Tokens.glyphSeen, words: "See your open windows" })
    readonly property var focusing: ({ glyph: Tokens.glyphWindows, words: "Bring a window to the front" })
    readonly property var windowsAndFocusing: ({ glyph: Tokens.glyphSeen, words: "See your open windows and bring one to the front" })
    readonly property var awake: ({ glyph: Tokens.glyphCoffee, words: "Keep the laptop awake" })
    readonly property var phrases: ({
        "notify.post": { glyph: Tokens.glyphBell, words: "Show notifications" },
        "power.inhibit": awake,
        "power.release": awake,
        "hypr.clients": windows,
        "hypr.active": windows,
        "hypr.focus_window": focusing,
        "arrangement.lid": { glyph: Tokens.glyphLaptop, words: "Know when the lid closes" },
        "bluetooth-controllers": { glyph: Tokens.glyphBluetooth, words: "See the settings your controllers keep" },
        "theme": { glyph: Tokens.glyphPalette, words: "Know your theme's colors" }
    })
    readonly property var appNames: ({
        "vscode": "VS Code",
        "visual studio code": "VS Code",
        "visual studio code - insiders": "VS Code",
        "code": "VS Code",
        "code-oss": "VS Code",
        "code-insiders": "VS Code",
        "ghostty": "Ghostty",
        "com.mitchellh.ghostty": "Ghostty"
    })

    function linesOf(given: var, devices: string): var {
        const named = [...(given.topics ?? []), ...(given.commands ?? [])].map(name => phraseOf(name, devices))
        const hooked = (given.hooks ?? []).map(hook => hookLine(hook))
        return merged(named.concat(hooked))
    }
    function phraseOf(name: string, devices: string): var {
        if (name === "bluetooth.devices")
            return { glyph: Tokens.glyphBluetooth, words: `See when your ${devices !== "" ? devices : "devices"} are connected` }
        return phrases[name] ?? { glyph: Tokens.glyphExtensions, words: name }
    }
    function hookLine(hook: var): var {
        if (hook.point !== "notify.incoming")
            return { glyph: Tokens.glyphExtensions, words: hook.point }
        return { glyph: Tokens.glyphBell, words: `Read and quiet notifications from ${appsNamed(hook.apps ?? [])}` }
    }
    function appsNamed(apps: var): string {
        if (apps.length === 0)
            return "every app"
        const names = apps.map(app => appNames[app] ?? app)
        const once = names.filter((name, at) => names.indexOf(name) === at)
        return Format.names(once, once.length)
    }
    function merged(lines: var): var {
        const said = lines.map(line => line.words)
        const both = said.includes(windows.words) && said.includes(focusing.words)
        return lines.map(line => both && line.words === windows.words ? windowsAndFocusing : line)
                    .filter((line, at, all) => !(both && line.words === focusing.words) && all.findIndex(other => other.words === line.words) === at)
    }
}
