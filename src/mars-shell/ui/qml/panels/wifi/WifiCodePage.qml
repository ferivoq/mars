pragma ComponentBehavior: Bound
import QtQuick

Page {
    id: page
    required property WifiCard panel
    name: "code"
    title: "Join with QR Code"

    readonly property bool inView: panel.isOpen && !!pages && pages.current === name
    readonly property bool joining: waitingForJoin && !!panel.s.joining
    property bool waitingForJoin: false
    property string triedCode: ""
    property string problem: ""

    function reset(): void {
        triedCode = ""
        problem = ""
    }
    function tryCode(): void {
        if (finder.code === "")
            triedCode = ""
        if (!inView || waitingForJoin || finder.code === triedCode)
            return
        triedCode = finder.code
        problem = ""
        waitingForJoin = true
        const log = Core.logged("wifi: join_code")
        Core.call("wifi.join_code", { text: triedCode }, (ok, r) => {
            log(ok, r)
            page.waitingForJoin = false
            if (ok)
                page.joined()
            else if (r.code !== "aborted")
                page.refused(Format.failure(r))
        })
    }
    function joined(): void {
        if (inView)
            pages.home()
    }
    function refused(why: string): void {
        if (!inView) {
            panel.fail(why)
            return
        }
        problem = why
        tryCode()
    }

    onInViewChanged: if (inView) reset()

    Column {
        width: parent.width
        spacing: Tokens.gap
        CodeFinder {
            id: finder
            objectName: "wifi.code.finder"
            width: parent.width
            camera: page.panel.camera
            accepted: page.joining
            onCodeChanged: page.tryCode()
            onTurnOnAsked: Core.call("camera.switch", { on: true }, page.panel.replyShowing("camera", why => page.problem = why, null))
        }
        Txt {
            objectName: "wifi.code.said"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            opacity: page.problem !== "" || page.joining || finder.showing ? 1 : 0
            role: page.problem !== "" ? "danger" : "body"
            text: page.problem !== "" ? page.problem
                : page.joining ? `Joining ${page.panel.s.joining}…`
                : "Hold the code up to the camera"
        }
    }
}
