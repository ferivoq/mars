pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: subpage

    required property PrintersPage page
    readonly property var printer: page.picked
    readonly property var ways: ({ usb: "USB cable", network: "Found on this network", added: "Added by address" })
    property string testedPrinter: ""

    name: "printer"
    title: printer.name ?? ""

    Connections {
        target: subpage.pages
        function onPageLeft(name: string): void {
            if (name === subpage.name)
                subpage.page.pickedId = ""
        }
    }
    Repeater {
        model: subpage.page.pickedId === "" ? [] : [subpage.page.pickedId]
        Column {
            width: parent?.width ?? 0
            PrinterPicture {
                anchors.horizontalCenter: parent.horizontalCenter
                large: true
                look: subpage.printer.look ?? "printer"
                picture: subpage.printer.picture ?? ""
            }
            Gap {}
            PrinterJobs {
                page: subpage.page
                printer: subpage.printer
            }
            PrinterChoices {
                page: subpage.page
                printer: subpage.printer
            }
            Header { text: "This printer" }
            SettingsGroup {
                SettingsRow {
                    title: "Status"
                    value: subpage.printer.status ?? ""
                }
                Repeater {
                    model: subpage.printer.supplies ?? []
                    SettingsRow {
                        required property var modelData
                        title: modelData.name || (subpage.printer.supply === "toner" ? "Toner" : "Ink")
                        value: `${modelData.percent}%`
                        subTone: modelData.low ? "danger" : ""
                        sub: modelData.low ? "Running low" : ""
                    }
                }
                SettingsRow {
                    title: "Connection"
                    value: subpage.ways[subpage.printer.way] ?? ""
                }
                SettingsRow {
                    title: "Print a test page"
                    sub: subpage.testedPrinter !== "" && subpage.testedPrinter === subpage.printer.id ? "Sent" : ""
                    clickable: true
                    onClicked: {
                        const id = subpage.printer.id
                        subpage.page.run("printers.test", { printer: id }, ok => subpage.testedPrinter = ok ? id : "")
                    }
                }
                SettingsRow {
                    visible: subpage.printer.way === "added"
                    title: "Remove…"
                    destructive: true
                    clickable: true
                    onClicked: subpage.page.askToRemove(subpage.printer)
                }
            }
        }
    }
}
