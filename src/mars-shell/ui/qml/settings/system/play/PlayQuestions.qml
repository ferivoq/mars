pragma ComponentBehavior: Bound
import QtQuick

QtObject {
    id: questions

    required property PlayFacts facts

    function heading(change: var): string {
        if (change.app !== "" || !change.changesTool)
            return `Set up ${facts.things[change.key] ?? facts.appName(change.app)}?`
        const tool = facts.toolAfter(change.game, change.tool)
        if (tool === facts.linuxVersion)
            return `Run the Linux version of ${change.game.name}?`
        return `Run ${change.game?.name ?? "Windows games"} with ${facts.toolName(tool)}?`
    }
    function words(change: var, bytes: real): string {
        const said = [needs(change, bytes > 0 ? Format.bytes(bytes) : "")]
        if (change.key === "run_with")
            said.push(...warnings(change))
        if (change.changesTool || change.setsUp)
            said.push("Steam will restart.")
        return said.filter(line => line !== "").join(" ")
    }
    function needs(change: var, size: string): string {
        if (change.app === "")
            return change.key === "upscale" && change.changesTool ? "Upscale needs GE-Proton." : ""
        if (change.key === "run_with")
            return size === "" ? "" : `It takes ${size} of space.`
        return `It needs ${facts.appName(change.app)}${size === "" ? "" : `, which takes ${size} of space`}.`
    }
    function warnings(change: var): list<string> {
        const tool = facts.toolAfter(change.game, change.tool)
        const said = []
        if (!facts.toolUpscales(tool) && facts.pictureOf(change.game).upscale !== "off")
            said.push("This turns Upscale off.")
        if (change.game !== null && facts.runsOnLinux(change.game) !== (tool === facts.linuxVersion))
            said.push("Saved games may not carry over.")
        return said
    }
    function button(change: var): string {
        return change.app !== "" || !change.changesTool ? "Set Up" : "Restart Steam"
    }
}
