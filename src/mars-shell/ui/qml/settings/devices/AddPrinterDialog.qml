pragma ComponentBehavior: Bound
import QtQuick

WindowDialog {
    id: dialog

    property string notice: ""
    property bool sending: false
    property int opening: 0
    readonly property bool filled: address.text.trim() !== ""

    signal refusedLate(var reply)

    function ask(): void {
        opening += 1
        sending = false
        notice = ""
        address.clear()
        open()
    }
    function submit(): void {
        if (!filled || sending)
            return
        notice = ""
        sending = true
        const sentIn = opening
        Core.call("printers.add", { address: address.text }, (ok, reply) => dialog.answered(sentIn, ok, reply))
    }
    function answered(sentIn: int, ok: bool, reply: var): void {
        if (!isOpen || sentIn !== opening) {
            if (!ok)
                refusedLate(reply)
            return
        }
        sending = false
        if (ok) {
            close()
            return
        }
        if (reply.code === "canceled")
            return
        notice = Format.failure(reply)
        shake()
    }

    title: "Add a printer by address"
    firstFocus: address

    Txt {
        width: parent.width
        role: "sub"
        wrapMode: Text.Wrap
        text: "For a printer that doesn’t show up on its own, common at offices and colleges. You’ll be asked for your password."
    }
    Field {
        id: address
        objectName: "printers.add.address"
        width: parent.width
        placeholder: "printer.example.org or 192.168.1.20"
        enabled: !dialog.sending
        onAccepted: dialog.submit()
    }
    Txt {
        width: parent.width
        height: Math.max(Tokens.authStatusHeight, implicitHeight)
        role: dialog.notice !== "" ? "danger" : "caption"
        wrapMode: Text.Wrap
        text: dialog.sending ? "Adding…" : dialog.notice
    }

    buttons: [
        Button {
            filled: true
            text: "Cancel"
            onClicked: dialog.dismiss()
        },
        Button {
            kind: "primary"
            text: "Add"
            enabled: dialog.filled && !dialog.sending
            onClicked: dialog.submit()
        }
    ]
}
