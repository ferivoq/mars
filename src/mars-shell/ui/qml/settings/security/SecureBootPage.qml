pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property SecureBootState secureBoot: SecureBootState {
        told: secureBootTopic.data
        menu: pageMenu
    }
    property bool looked: false

    function readAgainIfFailed(): void {
        if (looked || !secureBootTopic.ready)
            return
        looked = true
        if (secureBoot.unreadable !== "")
            run("secureboot.read", {}, null)
    }

    Component.onCompleted: readAgainIfFailed()

    Topic {
        id: secureBootTopic
        name: "secureboot"
        onReadyChanged: page.readAgainIfFailed()
    }

    aside: Menu { id: pageMenu }

    listShown: secureBootTopic.data.read === true

    EmptyState {
        visible: secureBootTopic.data.listed === false
        glyph: Tokens.glyphSecureBoot
        text: "Secure Boot can’t be set up on this computer."
    }
    SettingsGroup {
        visible: secureBootTopic.data.listed === true
        SettingsRow {
            title: "Secure Boot"
            sub: page.secureBoot.words
            subTone: page.secureBoot.troubled ? "danger" : ""
            busy: page.secureBoot.enrolling
            below: page.secureBoot.below
            trail: page.secureBoot.trail
        }
    }
}
