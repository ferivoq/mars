pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: state

    property string said
    property bool withComputer: true
    property bool withErrors: true
    property bool reading: false
    property bool sending: false
    property bool wholeLog: true
    property bool errorsRead: true
    property string computer
    property string errors
    property string text
    property string failure
    property string sent
    property var saved: null
    property var finishing: null
    property int opening: 0
    property int composing: 0
    readonly property bool hasComputer: computer !== ""
    readonly property bool hasErrors: errors !== ""
    readonly property bool canSend: !reading && !sending
    readonly property string errorsWords: {
        if (reading)
            return "Looking through the log…"
        if (!errorsRead)
            return "These couldn’t be read"
        if (!hasErrors)
            return wholeLog ? "There are none since the last start" : "Your account can’t read the computer’s errors"
        return wholeLog ? "Since the last start, in short form" : "Since the last start, from your own apps only"
    }

    function begin(): void {
        const mine = ++opening
        withComputer = true
        withErrors = true
        computer = ""
        errors = ""
        text = ""
        failure = ""
        sent = ""
        saved = null
        sending = false
        finishing = null
        errorsRead = true
        reading = true
        Core.call("about.report", {}, (ok, reply) => {
            if (mine !== state.opening)
                return
            state.reading = false
            if (!ok) {
                state.errorsRead = false
                state.failure = Format.failure(reply)
                return
            }
            state.computer = reply.computer
            state.errorsRead = reply.errors !== null
            state.errors = reply.errors ?? ""
            state.wholeLog = reply.whole_log
            state.compose()
        })
    }
    function request(): var {
        const wanted = { said: said }
        if (withComputer && hasComputer)
            wanted.computer = computer
        if (withErrors && hasErrors)
            wanted.errors = errors
        return wanted
    }
    function compose(): void {
        const mine = ++composing
        Core.call("about.report_text", request(), (ok, reply) => {
            if (mine !== state.composing)
                return
            if (!ok) {
                state.fail(reply)
                return
            }
            state.text = reply.text
            state.failure = ""
            const finish = state.finishing
            state.finishing = null
            if (finish)
                finish(reply)
        })
    }
    function fail(reply: var): void {
        sending = false
        finishing = null
        failure = Format.failure(reply)
    }
    function send(finish: var): void {
        if (!canSend)
            return
        const mine = opening
        sending = true
        failure = ""
        finishing = report => finish(report, mine)
        compose()
    }
    function openOnGitHub(): void {
        send((report, mine) => Core.call("clipboard.copy", { text: report.body }, (copied, why) => {
            if (!copied)
                console.warn(`clipboard.copy: ${Format.failure(why)}`)
            Launch.call("spawn.open", { uri: report.link }, (ok, reply) => {
                if (mine !== state.opening)
                    return
                if (!ok) {
                    state.fail(reply)
                    return
                }
                state.sending = false
                state.sent = copied ? "copied" : "opened"
            })
        }))
    }
    function saveAsFile(): void {
        send((report, mine) => Core.call("about.report_save", { text: report.text }, (ok, reply) => {
            if (mine !== state.opening)
                return
            if (!ok) {
                state.fail(reply)
                return
            }
            state.sending = false
            state.saved = reply
        }))
    }
    function showSaved(): void {
        Core.call("explorer.show", { items: [saved.path] }, Core.logged("about: show the report in Files"))
    }

    onSaidChanged: recompose.restart()
    onWithComputerChanged: compose()
    onWithErrorsChanged: compose()

    property Timer recompose: Timer {
        interval: Tokens.typingPauseMs
        onTriggered: if (!state.reading) state.compose()
    }
}
