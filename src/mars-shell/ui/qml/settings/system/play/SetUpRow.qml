pragma ComponentBehavior: Bound
import QtQuick

SettingsRow {
    id: row

    required property PlayFacts facts
    required property PlayChanges changes
    readonly property var games: facts.notSetUp
    readonly property bool several: games.length > 1
    readonly property string blocked: facts.playing !== null ? `Close ${facts.playing.name} first. Steam has to restart.` : ""

    visible: games.length > 0
    title: !several ? `${games[0]?.name ?? ""} isn’t set up yet`
         : games.length === facts.games.length ? "Your games aren’t set up yet"
         : `${Format.number(games.length)} games aren’t set up yet`
    sub: restarting.shown ? "Restarting Steam"
       : blocked !== "" ? blocked
       : `Set ${several ? "them" : "it"} up to use these settings. Steam will restart.`
    trail: Component {
        ProgressButton {
            label: "Set Up"
            primary: true
            busy: restarting.shown
            blocked: row.blocked
            onClicked: row.changes.setUp()
        }
    }

    Pending { id: restarting; active: row.changes.restartsFor(null, "set_up") }
}
