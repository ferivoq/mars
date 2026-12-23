pragma ComponentBehavior: Bound
import QtQuick

WindowDialog {
    id: report

    property string words
    property string failure
    property bool copied: false
    property int asked: 0

    function begin(): void {
        words = ""
        failure = ""
        copied = false
        open()
        const mine = ++asked
        Core.call("drivers.report", {}, (ok, reply) => {
            if (mine !== report.asked)
                return
            if (!ok) {
                report.failure = Format.failure(reply)
                return
            }
            report.words = reply.text ?? ""
            if (report.isOpen)
                copyButton.forceActiveFocus()
        })
    }
    function copy(): void {
        Core.call("clipboard.copy", { text: words }, (ok, reply) => {
            if (ok) {
                report.copied = true
                reset.restart()
            } else {
                report.failure = Format.failure(reply)
            }
        })
    }

    objectName: "drivers.report"
    title: "Report"
    cardWidth: Tokens.storeScriptWidth
    buttons: [
        Button {
            text: "Close"
            filled: true
            onClicked: report.dismiss()
        },
        Button {
            id: copyButton
            kind: "primary"
            text: report.copied ? "Copied" : "Copy"
            enabled: report.words !== ""
            onClicked: report.copy()
        }
    ]

    InsetCard {
        width: report.cardWidth
        ScrollBox {
            id: box
            width: parent.width
            maxHeight: Tokens.storeSheetScroll
            ReadText {
                width: box.width - box.indicatorRoom
                mono: true
                size: Tokens.secondary
                shown: report.words !== "" ? report.words : report.failure === "" ? "Reading your computer’s parts…" : ""
            }
        }
    }
    RowNote {
        width: report.cardWidth
        tone: report.failure !== "" ? "danger" : ""
        text: report.failure !== "" ? report.failure : "Your user name, this computer’s name, network addresses and serial numbers are left out."
    }
    Timer {
        id: reset
        interval: Tokens.copiedMs
        onTriggered: report.copied = false
    }
}
