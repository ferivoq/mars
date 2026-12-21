pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Grow {
    id: room

    required property BudsState buds
    required property string control
    required property var level
    required property string title
    required property var ends
    property string middle
    property bool showing: true
    property bool revealed: false

    readonly property bool known: level !== null && level.value !== null
    readonly property int most: level ? level.max : 0
    readonly property bool centred: middle !== ""
    readonly property real half: most / 2
    readonly property var marks: centred ? [[0, ends[0]], [half, middle], [most, ends[1]]]
                                         : [[0, ends[0]], [most, ends[1]]]

    function words(at: real): string {
        if (!known)
            return ""
        if (!centred)
            return `${at + 1} of ${most + 1}`
        return at === half ? middle : at < half ? `${ends[0]} ${half - at}` : `${ends[1]} ${at - half}`
    }

    width: parent ? parent.width : implicitWidth
    open: level !== null && showing

    SliderRow {
        objectName: "buds." + room.control
        groupItem: room
        revealed: room.revealed
        title: room.title
        sub: room.buds.trouble(room.control)
        subTone: "danger"
        value: room.words(snappedValue)
        to: room.most
        step: 1
        position: room.known ? room.level.value : room.centred ? room.half : room.most
        marks: room.marks
        settle: (asked, done) => room.buds.change(room.control, asked, done)
    }
}
