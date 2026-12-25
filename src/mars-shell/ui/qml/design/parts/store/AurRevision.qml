pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: revision

    property int asked: 0
    property bool checking: false
    property bool choosing: false
    property string plan
    property list<string> bases
    signal checked(given: var)
    signal checkFailed()
    signal chosen(given: var)
    signal choiceFailed(problem: string)

    readonly property int settleMs: 250

    function drop(): void {
        asked++
        checking = false
        choosing = false
        settling.stop()
    }
    function check(id: string): void {
        drop()
        checking = true
        send("store.check_aur", { plan: id }, given => revision.checked(given), () => revision.checkFailed())
    }
    function choose(id: string, wanted: list<string>): void {
        drop()
        choosing = true
        plan = id
        bases = wanted
        settling.restart()
    }
    function chooseNow(): void {
        settling.stop()
        send("store.choose_aur", { plan: plan, bases: bases }, given => revision.chosen(given), problem => revision.choiceFailed(problem))
    }
    function hurry(): void {
        if (settling.running)
            chooseNow()
    }
    function send(verb: string, args: var, took: var, refused: var): void {
        const mine = ++asked
        Core.call(verb, args, (ok, reply) => {
            if (mine !== revision.asked)
                return
            revision.checking = false
            revision.choosing = false
            if (ok)
                took(reply.plan)
            else
                refused(Format.failure(reply))
        })
    }

    Timer {
        id: settling
        interval: revision.settleMs
        onTriggered: revision.chooseNow()
    }
}
