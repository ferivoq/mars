pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: fetched

    required property string verb
    property var replies: ({})
    property var failures: ({})
    property var asked: ({})
    property var askedAgain: ({})
    property var watchers: ({})
    readonly property list<string> unreachedKeys: Object.keys(failures).filter(key => failures[key].unreached)
    readonly property bool unreached: unreachedKeys.length > 0
    signal arrived(var args, var reply)

    function keyOf(args: var): string {
        return JSON.stringify(args)
    }
    function replyOf(args: var): var {
        return replies[keyOf(args)]
    }
    function failureOf(args: var): string {
        return failures[keyOf(args)]?.text ?? ""
    }
    function watch(key: string, asker: AskWhenNear): void {
        watchers[key] = (watchers[key] ?? []).concat([asker])
    }
    function unwatch(key: string, asker: AskWhenNear): void {
        const left = (watchers[key] ?? []).filter(other => other !== asker)
        if (left.length > 0)
            watchers[key] = left
        else
            delete watchers[key]
    }
    function settle(key: string, reply: var): void {
        if (reply === undefined)
            delete replies[key]
        else
            replies[key] = reply
        repliesChanged()
        for (const asker of watchers[key] ?? [])
            asker.reply = reply
    }
    function isUnreached(args: var): bool {
        return failures[keyOf(args)]?.unreached ?? false
    }
    function fail(key: string, reply: var): void {
        failures[key] = { text: Format.failure(reply), unreached: reply.code === "unreachable" }
        failuresChanged()
    }
    function ask(args: var): void {
        const key = keyOf(args)
        if (replies[key] !== undefined || asked[key])
            return
        asked[key] = true
        Core.call(verb, args, (ok, reply) => {
            delete fetched.asked[key]
            if (!ok) {
                if (reply.code !== "disconnected")
                    fetched.fail(key, reply)
                return
            }
            if (fetched.failures[key] !== undefined) {
                delete fetched.failures[key]
                fetched.failuresChanged()
            }
            fetched.settle(key, reply)
            fetched.arrived(args, reply)
        })
    }
    function askAgain(): void {
        for (const key of unreachedKeys)
            ask(JSON.parse(key))
    }
    function lost(args: var): void {
        const key = keyOf(args)
        if (askedAgain[key])
            return
        askedAgain[key] = true
        settle(key, undefined)
        ask(args)
    }
    function loaded(args: var): void {
        delete askedAgain[keyOf(args)]
    }
}
