pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: device

    required property string picture
    property string intro: ""
    property string subject: ""
    property bool drawn: false
    property string drawnSubject: ""
    property DevicePictureFace front: one
    property DevicePictureFace coming: null

    function follow(): void {
        if (picture === "") {
            drawn = false
            return
        }
        const sameSubject = drawn && subject === drawnSubject
        const latest = coming ?? front
        if (sameSubject && picture === latest.picture && (intro === "" || latest.introduced))
            return
        drawn = true
        drawnSubject = subject
        if (!sameSubject) {
            coming?.clear()
            coming = null
            front.show(picture, intro)
            return
        }
        coming = front === one ? two : one
        coming.show(picture, intro)
        bringForward()
    }
    function bringForward(): void {
        if (!coming || !coming.ready)
            return
        front = coming
        coming = null
    }

    onPictureChanged: Qt.callLater(follow)
    onIntroChanged: Qt.callLater(follow)
    onSubjectChanged: Qt.callLater(follow)
    Component.onCompleted: follow()
    OnScreen.onShownChanged: {
        if (OnScreen.shown || drawn)
            return
        one.clear()
        two.clear()
    }

    DevicePictureFace {
        id: one
        anchors.fill: parent
        current: device.front === one
        awaited: device.coming === one
        leaving: two.shown
        onReadyChanged: device.bringForward()
    }
    DevicePictureFace {
        id: two
        anchors.fill: parent
        current: device.front === two
        awaited: device.coming === two
        leaving: one.shown
        onReadyChanged: device.bringForward()
    }
}
