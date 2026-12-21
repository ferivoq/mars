pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Column {
    id: section

    required property string heading
    default property alias rows: card.rows

    width: parent ? parent.width : implicitWidth

    Header {
        first: true
        text: section.heading
    }
    Group {
        id: card
        width: section.width
    }
}
