pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: pickPage

    required property var event
    required property string picked
    required property string fallback
    required property string fallbackName
    required property var themes
    required property bool fetching
    required property string previewing
    required property var act
    signal played(string id)

    readonly property bool followsTheme: event?.follows_theme ?? false
    readonly property string shownPick: soundPick.shown

    function choose(id: string): void {
        soundPick.choose(id, pickPage.act)
        if (id !== "" && id !== "none")
            played(id)
        else if (id === "" && fallback !== "" && fallback !== "none")
            played(fallback)
    }

    name: "sound"
    title: event?.label ?? ""

    SettingsGroup {
        SettingsRow {
            visible: pickPage.followsTheme
            choice: true
            title: "Theme’s own"
            value: pickPage.fallbackName
            check: pickPage.shownPick === ""
            clickable: true
            busy: waiting.shown && pickPage.shownPick === ""
            onClicked: pickPage.choose("")
        }
        SettingsRow {
            choice: true
            title: "None"
            check: pickPage.shownPick === "none" || (!pickPage.followsTheme && pickPage.shownPick === "")
            clickable: true
            onClicked: pickPage.choose(pickPage.followsTheme ? "none" : "")
        }
        Repeater {
            model: pickPage.themes
            SettingsRow {
                id: option
                required property var modelData
                choice: true
                title: modelData.name
                check: pickPage.shownPick === modelData.id
                clickable: true
                busy: waiting.shown && pickPage.shownPick === modelData.id
                onClicked: pickPage.choose(modelData.id)
                trail: Component {
                    PlayButton {
                        busy: pickPage.previewing === option.modelData.id
                        onClicked: pickPage.played(option.modelData.id)
                    }
                }
            }
        }
    }
    PageNote {
        text: pickPage.followsTheme ? "Theme’s own changes with the theme; any other pick stays until you choose a theme again."
            : "Off unless you pick one: it doesn’t come from the theme."
    }

    HeldPick { id: soundPick; inEffect: pickPage.picked }
    Pending { id: waiting; active: pickPage.fetching || soundPick.holding }
}
