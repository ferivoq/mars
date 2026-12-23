pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: device

    required property string picture
    property string intro: ""
    property string subject: ""
    property bool replays: false
    property bool drawn: false
    property string drawnSubject: ""
    property DevicePictureFace front: one
    property DevicePictureFace coming: null
    readonly property bool atRest: drawn && front.ready && (front.intro === "" || front.played)

    function follow(): void {
        if (picture === "") {
            drawn = false
            return
        }
        const sameSubject = drawn && subject === drawnSubject
        const latest = coming ?? front
        if (sameSubject && picture === latest.picture && (intro === "" || latest.introduced || replays))
            return
        if (!sameSubject) {
            showAtOnce()
            return
        }
        coming = front === one ? two : one
        coming.show(picture, playableIntro())
        bringForward()
    }
    function showAtOnce(): void {
        drawn = true
        drawnSubject = subject
        coming?.clear()
        coming = null
        front.show(picture, playableIntro())
    }
    function playableIntro(): string {
        return replays && !OnScreen.shown ? "" : intro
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
        if (replays && picture !== "") {
            if (!drawn || coming || front.picture !== picture || front.intro !== "" || playableIntro() !== "")
                showAtOnce()
            return
        }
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
