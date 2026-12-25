import QtQuick

Item {
    id: filePdf

    required property string path
    property string standIn: ""
    readonly property var document: ({ count: 1 })
    readonly property var pages: ({ current: 0 })
    readonly property real ratio: 0

    Txt {
        anchors.centerIn: parent
        width: filePdf.width
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        role: "sub"
        text: "PDF preview needs the real Mars"
    }
}
