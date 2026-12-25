pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property var catalog: catalogTopic.data
    readonly property var sounds: soundsTopic.data
    readonly property var themes: catalog.themes ?? []
    readonly property var events: catalog.events ?? []
    readonly property var alertEvents: events.filter(event => event.kind === "alert")
    readonly property var notificationEvents: alertEvents.filter(event => event.group === "notifications")
    readonly property var systemEvents: alertEvents.filter(event => event.group === "system")
    readonly property var typedEvents: events.filter(event => event.kind === "typing")
    readonly property list<string> typingIds: typedEvents.map(event => event.id)
    readonly property var themeChoices: themes.filter(theme => theme.sounds.some(id => !typingIds.includes(id)))
        .map(theme => ({ key: theme.id, name: theme.name }))
    readonly property string themeId: sounds.theme ?? ""
    readonly property int pickedByHand: alertEvents.filter(event => event.follows_theme && page.pickedOf(event.id) !== "").length
    property var opened: null

    function themeName(id: string): string {
        if (id === "none")
            return "None"
        return themes.find(theme => theme.id === id)?.name ?? id
    }
    function themesWith(event: string): var {
        return themes.filter(theme => theme.sounds.includes(event))
    }
    function sourceOf(event: string): string {
        return sounds.effective?.[event] ?? ""
    }
    function pickedOf(event: string): string {
        return sounds.picks?.[event] ?? ""
    }
    function playable(id: string): bool {
        return id !== "" && id !== "none"
    }
    function preview(event: string, id: string): void {
        const asked = { event: event, id: id }
        playing.run(asked, done => page.run("sounds.preview", asked, done))
    }
    function previewingFor(event: string): string {
        return playing.running && playing.about.event === event ? playing.about.id : ""
    }
    function open(event: var): void {
        opened = event
        page.enter("sound")
    }
    function chooseTheme(id: string, done: var): void {
        if (page.themesWith("message").some(theme => theme.id === id))
            page.preview("message", id)
        page.run("sounds.theme", { id: id }, done)
    }

    InFlight { id: playing }

    Topic { id: catalogTopic; name: "sounds.catalog" }
    Topic { id: soundsTopic; name: "sounds" }

    component SoundTiles: SettingsGroup {
        id: group
        required property var events
        visible: events.length > 0
        ChoiceGrid {
            id: grid
            x: Tokens.settingsCardPad
            width: parent.width - 2 * Tokens.settingsCardPad
            topPadding: Tokens.settingsCardPad
            bottomPadding: Tokens.settingsCardPad
            least: Tokens.soundTileWidth
            columns: fitting
            count: group.events.length
            Repeater {
                model: group.events
                SoundTile {
                    id: tile
                    required property var modelData
                    readonly property string eventId: modelData.id
                    readonly property string source: page.sourceOf(eventId)
                    width: grid.cardWidth
                    glyph: Tokens.soundGlyphs[eventId] ?? Tokens.glyphSound
                    title: modelData.label
                    sourceName: source !== "" ? page.themeName(source) : ""
                    picked: modelData.follows_theme && page.pickedOf(eventId) !== ""
                    playable: page.playable(source)
                    busy: (page.sounds.busy ?? []).includes(eventId)
                    onPlayed: page.preview(eventId, tile.source)
                    onChangeAsked: page.open(tile.modelData)
                }
            }
        }
    }

    SettingsGroup {
        SettingsRow {
            title: "Theme"
            value: page.themeName(page.themeId)
            chevron: true
            clickable: true
            onClicked: page.enter("theme")
        }
    }

    Header {
        text: "Notifications"
        above: Tokens.groupGap
        visible: page.notificationEvents.length > 0
        trail: page.pickedByHand > 0 ? useTheme : null
    }
    SoundTiles { events: page.notificationEvents }

    Header { text: "System"; above: Tokens.groupGap; visible: page.systemEvents.length > 0 }
    SoundTiles { events: page.systemEvents }

    Header { text: "Typing"; above: Tokens.groupGap; visible: page.typedEvents.length > 0 }
    SettingsGroup {
        visible: page.typedEvents.length > 0
        Repeater {
            model: page.typedEvents
            SettingsRow {
                required property var modelData
                readonly property string source: page.sourceOf(modelData.id)
                title: modelData.label
                value: source !== "" ? page.themeName(source) : ""
                chevron: true
                clickable: true
                onClicked: page.open(modelData)
            }
        }
    }

    Component {
        id: useTheme
        Button {
            kind: "link"
            text: `Use the theme’s for all ${page.pickedByHand}`
            onClicked: page.run("sounds.theme", { id: page.themeId }, null)
        }
    }

    subpages: [
        SoundThemePage {
            themes: page.themeChoices
            chosen: page.themeId
            act: (id, done) => page.chooseTheme(id, done)
        },
        SoundPickPage {
            readonly property string eventId: page.opened?.id ?? ""
            event: page.opened
            picked: page.pickedOf(eventId)
            fallback: page.sounds.defaults?.[eventId] ?? ""
            fallbackName: fallback !== "" ? page.themeName(fallback) : ""
            themes: page.themesWith(eventId)
            fetching: (page.sounds.busy ?? []).includes(eventId)
            previewing: page.previewingFor(eventId)
            act: (id, done) => page.run("sounds.pick", { event: eventId, id: id === "" ? null : id }, done)
            onPlayed: id => page.preview(eventId, id)
        }
    ]
}
