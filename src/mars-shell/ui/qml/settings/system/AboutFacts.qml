pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: facts

    property var about: null
    property var screens: []
    property real updated: 0
    readonly property string name: about?.os.name ?? ""
    readonly property string version: about ? [versionWords(about.os.version), updatedWords(updated)].filter(words => words !== "").join(", ") : ""
    readonly property string checkout: about?.mars.deployed ? buildWords(about.mars) : ""
    readonly property var software: about ? told([
        { title: "Kernel", fact: about.kernel ?? "" },
        { title: "Hyprland", fact: about.hyprland ?? "" }
    ]) : []
    readonly property var computer: about ? told([
        { title: about.device?.is_board ? "Motherboard" : "Model", fact: about.device?.name ?? "" },
        { title: "Processor", fact: about.processor.name, about: processorWords(about.processor) },
        ...about.graphics.map((chip, at) => ({ title: chipTitle(at), fact: chip.name, about: chipWords(chip) })),
        { title: "Memory", fact: Format.memory(about.memory_bytes) },
        { title: "Storage", fact: Format.storage(about.disk.free, about.disk.total), used: usedShare(about.disk) },
        ...screens.map(screen => ({ title: "Screen", fact: screenSize(screen), about: screenWords(screen) })),
        { title: "Firmware", fact: about.firmware?.version ?? "", about: monthWords(about.firmware?.month ?? "") }
    ]) : []
    readonly property string text: about ? [
        `${name} ${about.os.version ?? ""} (${buildWords(about.mars)})`,
        ...computer.concat(software).map(row => `${row.title}: ${row.fact}${row.about ? ` (${row.about})` : ""}`)
    ].join("\n") : ""

    function told(rows: var): var {
        return rows.filter(row => row.fact !== "")
    }
    function versionWords(version: var): string {
        return version ? `Version ${version}` : ""
    }
    function updatedWords(seconds: real): string {
        if (!seconds)
            return ""
        const when = new Date(seconds * 1000)
        const days = Format.daysBack(when)
        return days === 0 ? "updated today" : days === 1 ? "updated yesterday" : `updated ${Format.longDate(when)}`
    }
    function buildWords(mars: var): string {
        return mars.changes ? `${mars.version}, with local changes` : mars.version
    }
    function processorWords(processor: var): string {
        const cores = processor.cores > 0 ? Format.count(processor.cores, "core", "cores") : ""
        return [processor.maker ?? "", cores].filter(words => words !== "").join(", ")
    }
    function chipTitle(at: int): string {
        return at === 0 ? "Graphics" : at === 1 ? "Second graphics" : "More graphics"
    }
    function chipWords(chip: var): string {
        if (!chip.built_in)
            return chip.maker ?? ""
        return chip.maker ? `${chip.maker}, part of the processor` : "Part of the processor"
    }
    function usedShare(disk: var): real {
        return disk.total > 0 ? 1 - disk.free / disk.total : 0
    }
    function screenSize(screen: var): string {
        const shown = screen.resolutions.find(resolution => resolution.key === screen.resolution)
        return shown ? `${shown.width} × ${shown.height}` : ""
    }
    function screenWords(screen: var): string {
        return `${screen.internal ? "Built in" : screen.name}, ${Math.round(screen.rate)} Hz`
    }
    function monthWords(month: string): string {
        const parts = month.split("-").map(Number)
        return parts.length === 2 ? Qt.formatDate(new Date(parts[0], parts[1] - 1, 1), "MMMM yyyy") : ""
    }
}
