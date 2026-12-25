pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: all

    required property PhonesPage page
    required property var preferences
    required property var group
    required property bool canHost
    readonly property string usualFolder: Shell.shownPath(preferences.usual_folder ?? "")
    readonly property string chosenFolder: Shell.shownPath(preferences.chosen_folder ?? "")
    readonly property bool directFailed: !!preferences.direct_wifi && group.state === "error"

    function pickFolder(choice: string): void {
        page.run(choice === "usual" ? "link.default_folder" : "link.choose_folder", {}, null)
    }

    Header { text: "All devices" }
    SettingsGroup {
        SettingsRow {
            lead: Tokens.glyphCopy
            title: "Share what you copy"
            sub: all.preferences.share_copies ? "Copy text or a picture here, then paste it on a device" : "What you copy stays on this laptop"
            trail: Component {
                Switch {
                    checked: !!all.preferences.share_copies
                    act: (on, done) => all.page.run("link.share_copies", { on: on }, done)
                }
            }
        }
        SettingsRow {
            objectName: "link.group"
            visible: all.canHost
            lead: Tokens.glyphDirectLink
            title: "Direct Wi-Fi link"
            sub: all.directFailed ? `Not working: ${all.group.detail}`
                : all.preferences.direct_wifi ? "Devices can connect when there’s no shared Wi-Fi" : "Devices need the same Wi-Fi, a cable or Bluetooth"
            subTone: all.directFailed ? "attention" : ""
            trail: Component {
                Switch {
                    checked: !!all.preferences.direct_wifi
                    act: (on, done) => all.page.run("link.direct_wifi", { on: on }, done)
                }
            }
        }
        SettingsRow {
            objectName: "link.folder"
            lead: Tokens.glyphFolderDownload
            title: "Save received files in"
            value: all.chosenFolder || all.usualFolder
            pickMenu: all.page.pageMenu
            pickOptions: (all.chosenFolder !== "" ? [[all.chosenFolder, "chosen"]] : []).concat([[all.usualFolder, "usual"], null, ["Choose a folder…", "choose"]])
            pickChosen: all.chosenFolder !== "" ? "chosen" : "usual"
            onPickMade: choice => all.pickFolder(choice)
        }
    }
}
