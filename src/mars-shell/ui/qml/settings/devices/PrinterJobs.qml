pragma ComponentBehavior: Bound
import QtQuick

SettingsGroup {
    id: group

    required property PrintersPage page
    required property var printer
    readonly property var jobs: group.page.jobs.filter(job => job.printer === group.printer.id)

    visible: jobs.length > 0

    function wordsFor(job: var): string {
        if (group.printer.attention)
            return `Waiting · ${group.printer.status}`
        if (!job.printing)
            return "Waiting to print"
        return job.pages_done > 0 ? `Printing · ${Format.count(job.pages_done, "page", "pages")} done` : "Printing"
    }

    Repeater {
        model: group.jobs
        SettingsRow {
            id: row
            required property var modelData
            title: modelData.title || "Document"
            sub: group.wordsFor(modelData)
            trail: Component {
                Button {
                    text: "Cancel"
                    filled: true
                    onClicked: group.page.run("printers.cancel", { job: row.modelData.id }, null)
                }
            }
        }
    }
}
