pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: map

    property var home: null
    property var pointed: null
    property string pointedLabel
    property bool picking: false
    property string accessibleName
    signal pointedAt(real latitude, real longitude)
    signal pointedAway()
    signal clickedAt(real latitude, real longitude)

    readonly property bool pointerInside: pointer.containsMouse
    readonly property real degreesTall: Tokens.worldMapNorth - Tokens.worldMapSouth

    implicitHeight: Math.round(width / Tokens.worldMapAspect)
    Accessible.role: Accessible.Graphic
    Accessible.name: map.accessibleName

    function xOf(longitude: real): real {
        return (longitude + 180) / 360 * width
    }
    function yOf(latitude: real): real {
        return (Tokens.worldMapNorth - latitude) / degreesTall * height
    }
    function latitudeAt(y: real): real {
        return Tokens.worldMapNorth - y / height * degreesTall
    }
    function longitudeAt(x: real): real {
        return x / width * 360 - 180
    }
    function sunOverhead(minute: real): point {
        const now = new Date(minute * Format.minuteMs)
        const yearStart = Date.UTC(now.getUTCFullYear(), 0, 0)
        const dayOfYear = (now.getTime() - yearStart) / Format.dayMs
        const tilt = -23.44 * Math.cos(2 * Math.PI * (dayOfYear + 10) / 365)
        const hours = now.getUTCHours() + now.getUTCMinutes() / 60
        return Qt.point((12 - hours) * 15 * Math.PI / 180, tilt * Math.PI / 180)
    }

    RoundedBox {
        anchors.fill: parent
        Concentric.minimum: Tokens.block
        radius: Concentric.largest
        color: Theme.alpha(Theme.bg, Tokens.worldMapGroundAlpha)
    }

    Image {
        id: landPicture
        visible: false
        smooth: false
        source: "qrc:/map/land.png"
    }
    ShaderEffect {
        anchors.fill: parent
        readonly property Image land: landPicture
        readonly property size size: Qt.size(width, height)
        readonly property size dots: Tokens.worldMapDots
        readonly property point latitudes: Qt.point(Tokens.worldMapNorth, Tokens.worldMapSouth)
        readonly property point landLatitudes: Qt.point(Tokens.worldMapLandNorth, Tokens.worldMapLandSouth)
        readonly property point sunAt: map.sunOverhead(Clock.minute)
        readonly property real dotRadius: Tokens.worldMapDotRadius
        readonly property color dayColor: Theme.mix(Theme.fg, Theme.yellow, Tokens.worldMapDayWarmth)
        readonly property color nightColor: Theme.alpha(Theme.fg, Tokens.worldMapNightAlpha)
        fragmentShader: "qrc:/shaders/daylight.frag.qsb"
    }

    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: map.picking ? Qt.CrossCursor : Qt.PointingHandCursor
        onPositionChanged: mouse => map.pointedAt(map.latitudeAt(mouse.y), map.longitudeAt(mouse.x))
        onExited: map.pointedAway()
        onClicked: mouse => map.clickedAt(map.latitudeAt(mouse.y), map.longitudeAt(mouse.x))
    }

    component Pin: RoundedBox {
        id: pin
        required property var place
        property real across: Tokens.mapPin
        visible: place !== null
        x: map.xOf(longitudeSpring.value) - width / 2
        y: map.yOf(latitudeSpring.value) - height / 2
        width: across + 2 * Tokens.mapPinRim
        height: width
        radius: Tokens.pill
        border.width: Tokens.mapPinRim
        border.color: Theme.alpha(Theme.bg, Tokens.worldMapRimAlpha)
        property bool placed: false
        property bool travels: true

        onPlaceChanged: {
            if (place && placed && travels) {
                longitudeSpring.target = place.longitude
                latitudeSpring.target = place.latitude
            } else if (place) {
                longitudeSpring.jump(place.longitude)
                latitudeSpring.jump(place.latitude)
            }
            placed = place !== null
        }
        Spring { id: longitudeSpring; feel: Feels.glide }
        Spring { id: latitudeSpring; feel: Feels.glide }
    }

    Pin {
        place: map.home
        color: Theme.accent
    }
    Pin {
        visible: place !== null && map.picking
        place: map.pointed
        travels: false
        across: Tokens.mapPointedPin
        color: Theme.fg
    }

    RoundedBox {
        id: tag
        visible: map.pointed !== null && map.pointedLabel !== ""
        readonly property real pinX: map.pointed ? map.xOf(map.pointed.longitude) : 0
        readonly property real pinY: map.pointed ? map.yOf(map.pointed.latitude) : 0
        readonly property real clear: Tokens.mapPin / 2 + Tokens.mapPinRim + Tokens.mapTagGap
        width: tagText.implicitWidth + 2 * Tokens.gap
        height: tagText.implicitHeight + Tokens.controlGap
        x: Math.round(Math.max(Tokens.mapTagGap, Math.min(map.width - width - Tokens.mapTagGap, pinX - width / 2)))
        y: Math.round(pinY - clear - height >= 0 ? pinY - clear - height : pinY + clear)
        radius: Tokens.controlCorner(height)
        color: Theme.surface
        Txt {
            id: tagText
            anchors.centerIn: parent
            role: "sub"
            num: true
            text: map.pointedLabel
        }
    }
}
