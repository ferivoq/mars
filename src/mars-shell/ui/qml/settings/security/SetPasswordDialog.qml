pragma ComponentBehavior: Bound
import QtQuick

WindowDialog {
    id: dialog

    property int uid: -1
    property string who
    property string notice: ""
    property bool sending: false
    property int asked: 0
    readonly property bool filled: fresh.text !== "" && again.text !== ""

    function ask(person: int, name: string): void {
        clearAll()
        asked += 1
        sending = false
        uid = person
        who = name
        open()
    }
    function clearAll(): void {
        notice = ""
        fresh.clear()
        again.clear()
    }
    function submit(): void {
        if (!filled || sending)
            return
        if (fresh.text !== again.text) {
            notice = "The passwords don’t match."
            again.clear()
            again.focusField()
            shake()
            return
        }
        notice = ""
        sending = true
        const mine = asked
        Core.call("users.set_password", { uid: uid, password: fresh.text }, (ok, reply) => {
            if (dialog.asked === mine)
                dialog.answered(ok, reply)
        })
    }
    function answered(ok: bool, reply: var): void {
        sending = false
        if (ok) {
            clearAll()
            close()
            return
        }
        notice = Format.failure(reply)
        shake()
    }

    title: `Set a new password for ${who}`
    firstFocus: fresh
    onDismissed: clearAll()

    Txt {
        width: parent.width
        role: "sub"
        wrapMode: Text.Wrap
        text: "They sign in with it from now on. Passwords their apps saved open only with the old one."
    }
    Field {
        id: fresh
        objectName: "users.setPassword.new"
        width: parent.width
        password: true
        placeholder: "New password"
        enabled: !dialog.sending
        onAccepted: again.focusField()
    }
    Field {
        id: again
        objectName: "users.setPassword.again"
        width: parent.width
        password: true
        placeholder: "New password again"
        enabled: !dialog.sending
        onAccepted: dialog.submit()
    }
    Txt {
        width: parent.width
        height: Math.max(Tokens.authStatusHeight, implicitHeight)
        role: dialog.notice !== "" ? "danger" : "caption"
        wrapMode: Text.Wrap
        text: dialog.sending ? "Setting it…" : dialog.notice
    }

    buttons: [
        Button {
            filled: true
            text: "Cancel"
            onClicked: dialog.dismiss()
        },
        Button {
            kind: "primary"
            text: "Set password"
            enabled: dialog.filled && !dialog.sending
            onClicked: dialog.submit()
        }
    ]
}
