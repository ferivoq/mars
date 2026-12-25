pragma ComponentBehavior: Bound
import QtQuick

WindowDialog {
    id: report

    property string words
    property string failure
    property int asked: 0

    function begin(): void {
        words = ""
        failure = ""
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

    objectName: "drivers.report"
    title: "Report"
    cardWidth: Tokens.storeScriptWidth
    buttons: [
        Button {
            text: "Close"
            filled: true
            onClicked: report.dismiss()
        },
        CopyWordsButton {
            id: copyButton
            objectName: "drivers.copyReport"
            kind: "primary"
            words: report.words
            onFailed: why => report.failure = why
            onCopiedChanged: if (copied) report.failure = ""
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
}
