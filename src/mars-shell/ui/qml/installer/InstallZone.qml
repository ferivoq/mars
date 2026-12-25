pragma ComponentBehavior: Bound
import QtQuick

InstallStep {
    id: page

    readonly property int noMatch: 3
    readonly property var all: Catalog.zones
    readonly property var here: all.find(entry => entry.id === flow.zone) ?? null
    readonly property var suggested: {
        const first = [flow.detectedZone, flow.language.zone].filter(id => id !== "")
        const anchor = all.find(entry => entry.id === first[0]) ?? null
        const offset = anchor?.offset ?? ""
        const picks = []
        for (const id of first) {
            const entry = all.find(candidate => candidate.id === id)
            if (entry && !picks.includes(entry))
                picks.push(entry)
        }
        for (const entry of all) {
            if (picks.length >= Tokens.installerPickShown)
                break
            if (anchor && entry.country === anchor.country && entry.country !== "" && !picks.includes(entry))
                picks.push(entry)
        }
        for (const entry of all) {
            if (picks.length >= Tokens.installerPickShown)
                break
            if (offset !== "" && !picks.includes(entry) && entry.offset === offset)
                picks.push(entry)
        }
        const chosen = all.find(entry => entry.id === flow.zone)
        if (chosen && !picks.includes(chosen))
            picks.splice(Tokens.installerPickShown - 1, picks.length, chosen)
        return picks
    }

    function placeOf(entry: var): string {
        return entry.country !== "" ? `${entry.city}, ${entry.country}` : entry.city
    }
    function squeezed(text: string): string {
        return text.toLowerCase().replace(/\s/g, "").replace(/−/g, "-")
    }

    function plainName(text: string): string {
        return text.normalize("NFKD").replace(/[\u0300-\u036f'’.]/g, "").toLowerCase()
                   .replace(/[\s\/_,()+-]+/g, " ").trim()
    }
    function closeness(names: var, query: string): int {
        let closest = noMatch
        for (const name of names ?? []) {
            if (name === query)
                return 0
            if (name.startsWith(query))
                closest = Math.min(closest, 1)
            else if (name.includes(` ${query}`))
                closest = Math.min(closest, 2)
        }
        return closest
    }
    function nameRank(names: var, query: string): int {
        const kinds = [names.countries, (names.codes ?? []).filter(code => code === query),
                       names.states, names.partial_states, names.cities]
        for (let kind = 0; kind < kinds.length; kind++) {
            const close = closeness(kinds[kind], query)
            if (close < noMatch)
                return kind * noMatch + close
        }
        return -1
    }
    function offsetRank(offset: string, asked: string): int {
        const own = squeezed(offset)
        return own === asked ? 0 : own.startsWith(asked) ? 1 : -1
    }
    function found(query: string): var {
        const offset = squeezed(query).replace(/^(utc|gmt)(?=[+-])/, "")
        const byOffset = /^[+-]/.test(offset)
        const plain = plainName(query)
        if (!byOffset && plain === "")
            return []
        return all.map((entry, position) => ({
                entry, position,
                rank: byOffset ? offsetRank(entry.offset, `utc${offset}`) : nameRank(entry.names, plain)
            }))
            .filter(match => match.rank >= 0)
            .sort((left, right) => left.rank - right.rank || left.position - right.position)
            .map(match => match.entry)
    }

    title: InstallerWords.zone.title
    line: here ? InstallerWords.zone.line(Zones.timeIn(here.id, Clock.minute), Zones.dayIn(here.id, Clock.minute), here.city) : ""
    nextEnabled: !!here
    first: search
    onProceeded: flow.next()

    Column {
        width: page.bodyWidth
        spacing: Tokens.gap

        InstallSearchPick {
            id: search
            width: parent.width
            entries: page.all
            suggested: page.suggested
            chosen: page.flow.zone
            placeholder: InstallerWords.zone.search
            noun: InstallerWords.zone.noun
            name: InstallerWords.zone.list
            titleOf: entry => page.placeOf(entry)
            captionOf: entry => InstallerWords.zone.caption(Zones.timeIn(entry.id, Clock.minute), Zones.offsetOf(entry.id, Clock.minute))
            search: query => page.found(query)
            onChose: entry => page.flow.zone = entry.id
            onEntered: page.proceed()
        }
        Txt {
            width: parent.width
            visible: page.problem !== ""
            role: "danger"
            wrapMode: Text.Wrap
            text: page.problem
        }
    }
}
