pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: drawing

    required property string look
    required property string picture
    property bool large: false

    readonly property int size: large ? 132 : 28
    readonly property real tallness: 0.72
    readonly property int sourceSide: 256
    readonly property bool ownShown: own.status === Image.Ready

    implicitWidth: size
    implicitHeight: Math.round(size * tallness)

    Image {
        id: own
        anchors.fill: parent
        visible: drawing.ownShown
        source: drawing.picture !== "" ? Tokens.fileUrl(drawing.picture) : ""
        sourceSize: Qt.size(drawing.sourceSide, drawing.sourceSide)
        fillMode: Image.PreserveAspectFit
        asynchronous: true
        smooth: true
        mipmap: true
    }
    Image {
        anchors.fill: parent
        visible: !drawing.ownShown
        source: `qrc:/printers/${drawing.look}.png`
        fillMode: Image.PreserveAspectFit
        smooth: true
        mipmap: true
    }
}
