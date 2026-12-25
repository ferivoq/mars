import QtQuick

Item {
    id: viewerPdf

    required property var row
    property bool chromeShown: true
    property bool listShown: false
    readonly property var pages: null
    readonly property var document: null
    readonly property bool listable: false

    Txt {
        anchors.centerIn: parent
        role: "empty"
        text: "PDFs need the real Mars"
    }
}
