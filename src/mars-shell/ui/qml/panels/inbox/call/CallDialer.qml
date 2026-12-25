pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: dialer

    property bool busy: false
    property int token: 0
    property string problem: ""
    property string refusal: ""
    signal placed()

    function dial(number: string, sim: string): void {
        if (busy || number === "")
            return
        reset()
        busy = true
        const asked = token
        Core.call("inbox.call_number", sim !== "" ? { number: number, sim: sim } : { number: number }, (ok, reply) => {
            Core.logged("inbox: call_number")(ok, reply)
            if (asked !== dialer.token)
                return
            dialer.busy = false
            if (ok) {
                dialer.placed()
                return
            }
            dialer.refusal = reply?.code ?? ""
            dialer.problem = dialer.words(reply)
        })
    }
    function words(reply: var): string {
        if (reply?.code === "unavailable")
            return "No linked phone can place calls"
        if (reply?.code === "bad_request")
            return "That isn't a phone number"
        return (reply?.msg ?? "") !== "" ? reply.msg : "The call didn't start. Try again."
    }
    function reset(): void {
        token += 1
        busy = false
        clear()
    }
    function clear(): void {
        problem = ""
        refusal = ""
    }
}
