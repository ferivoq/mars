pragma ComponentBehavior: Bound
import QtQuick

Image {
    id: device

    required property string picture

    source: picture !== "" ? "file://" + picture : ""
    sourceSize: Qt.size(Math.ceil(width * Shell.devicePixelRatio(device)), Math.ceil(height * Shell.devicePixelRatio(device)))
    fillMode: Image.PreserveAspectFit
    asynchronous: true
    smooth: true
    cache: false
}
