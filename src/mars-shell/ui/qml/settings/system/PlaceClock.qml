pragma ComponentBehavior: Bound
import QtQuick

SettingsGroup {
    id: placeClock

    required property SettingsPage page
    required property var region
    required property bool picking
    signal opened()
    signal picked()

    readonly property int offset: region.offset ?? 0
    readonly property bool byHand: region.ntp === false
    readonly property var wall: Format.wallClock(sending.running ? sentMinute : Clock.minute + turned, offset)
    readonly property string place: {
        const city = region.city
        if (!city)
            return Format.zoneCity
        return city.name === city.country ? city.name : `${city.name}, ${city.country}`
    }
    property int turned: 0
    property real sentMinute: 0
    property var pointed: null
    onPickingChanged: pointed = null
    onByHandChanged: turned = 0

    function point(latitude: real, longitude: real): void {
        if (picking) {
            finder.ask({ latitude: latitude, longitude: longitude }, (ok, reply) => {
                if (ok && map.pointerInside && placeClock.picking)
                    placeClock.pointed = reply.city
            })
            return
        }
        const city = region.city
        const near = city && Math.hypot(city.latitude - latitude, city.longitude - longitude) < Tokens.worldMapNearDegrees
        pointed = near ? { name: city.name, latitude: city.latitude, longitude: city.longitude, offset: offset } : null
    }
    function pick(latitude: real, longitude: real): void {
        if (!picking) {
            opened()
            return
        }
        chooser.ask({ latitude: latitude, longitude: longitude }, (ok, reply) => {
            if (ok && reply.city)
                placeClock.page.run("region.set", { city: reply.city.id }, set => {
                    if (set)
                        placeClock.picked()
                })
        })
    }
    function setClock(): void {
        const minutes = turned
        sentMinute = Clock.minute + turned
        sending.run("clock", landed => page.run("region.set", { turn_clock: minutes }, (ok, reply) => {
            if (ok)
                placeClock.turned = 0
            landed(ok, reply)
        }))
    }

    InFlight { id: sending }
    NewestCall {
        id: finder
        act: (spot, done) => Core.call("region.city_at", spot, done)
    }
    NewestCall {
        id: chooser
        act: finder.act
    }

    DaylightMap {
        id: map
        width: parent.width
        home: placeClock.region.city ?? null
        picking: placeClock.picking
        pointed: placeClock.pointed
        pointedLabel: placeClock.pointed ? `${placeClock.pointed.name} ${Format.timeAt(Clock.minute, placeClock.pointed.offset)}` : ""
        accessibleName: placeClock.place !== "" ? `World map, ${placeClock.place}` : "World map"
        onPointedAt: (latitude, longitude) => placeClock.point(latitude, longitude)
        onPointedAway: placeClock.pointed = null
        onClickedAt: (latitude, longitude) => placeClock.pick(latitude, longitude)
    }
    Item {
        width: parent.width
        height: Math.max(clock.height, words.height) + 2 * Tokens.cardPad

        TurnedClock {
            id: clock
            x: Tokens.cardPad
            anchors.verticalCenter: parent.verticalCenter
            hour: placeClock.wall.hour
            minute: placeClock.wall.minute
            turnable: placeClock.byHand
            enabled: !sending.running
            onTurned: minutes => placeClock.turned += minutes
        }
        PlaceWords {
            id: words
            x: clock.x + clock.width + Tokens.cardPad
            width: parent.width - x - Tokens.cardPad
            anchors.verticalCenter: parent.verticalCenter
            date: placeClock.wall.date
            place: placeClock.place
            byHand: placeClock.byHand
            turned: placeClock.turned !== 0
            sending: sending.running
            onDayTurned: days => placeClock.turned += days * Format.dayMs / Format.minuteMs
            onSetAsked: placeClock.setClock()
            onDismissed: placeClock.turned = 0
        }
    }
}
