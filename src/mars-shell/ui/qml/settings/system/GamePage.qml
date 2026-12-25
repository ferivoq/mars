pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property bool seen: OnScreen.shown
    readonly property bool steamMissing: gameTopic.ready && gameTopic.data.steam_installed === false
    property var listed: ({})
    readonly property bool gamesShown: !steamMissing && facts.ready

    onEndReached: list.showMore()

    Topic { id: gameTopic; name: "gamemode" }
    Topic {
        id: gamesTopic
        name: page.seen ? "gamemode.games" : ""
        onChanged: if (gamesTopic.data.games !== undefined) page.listed = gamesTopic.data
    }
    Topic { id: batteryTopic; name: "power.battery" }
    PlayFacts {
        id: facts
        told: gameTopic.data
        listed: page.listed
        hasBattery: batteryTopic.data.present === true
    }
    RowAccordion {
        id: accordion
        box: page.scroller
    }

    GetSteam {
        visible: page.steamMissing
        changes: changes
    }
    PlayingNow {
        visible: page.gamesShown && facts.playing !== null
        facts: facts
        changes: changes
        accordion: accordion
        menu: menu
    }
    Column {
        width: parent.width
        visible: page.gamesShown
        Header { text: "For every game" }
        SettingsGroup {
            SetUpRow {
                facts: facts
                changes: changes
            }
            PictureRows {
                facts: facts
                changes: changes
                menu: menu
            }
        }
        GameList {
            id: list
            facts: facts
            changes: changes
            accordion: accordion
            menu: menu
        }
    }
    WhilePlaying {
        page: page
        choices: gameTopic.data.choices ?? ({})
        hasBattery: facts.hasBattery
    }
    aside: [
        Menu { id: menu },
        PlayChanges {
            id: changes
            page: page
            facts: facts
            seen: page.seen
        }
    ]
}
