pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: detail

    required property PlayFacts facts
    required property PlayChanges changes
    required property Menu menu
    required property var game
    property int nestedInset: Tokens.textIndent
    property bool whilePlaying: true

    PictureRows {
        facts: detail.facts
        changes: detail.changes
        menu: detail.menu
        game: detail.game
        nested: true
        nestedInset: detail.nestedInset
        whilePlaying: detail.whilePlaying
    }
    SettingsRow {
        visible: detail.game !== null && detail.game.own !== null
        nested: true
        nestedInset: detail.nestedInset
        title: `${detail.game?.name ?? ""} has its own settings`
        sub: "Reset them to match every game"
        trail: Component {
            Button {
                filled: true
                text: "Reset"
                Accessible.name: `Reset ${detail.game?.name ?? ""}`
                onClicked: detail.changes.reset(detail.game)
            }
        }
    }
}
