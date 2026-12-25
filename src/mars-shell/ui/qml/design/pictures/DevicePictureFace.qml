pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: face

    required property bool current
    required property bool awaited
    required property real leaving
    property string picture: ""
    property string intro: ""
    property bool introduced: false
    property bool played: false
    readonly property real away: 0.96
    readonly property real startsUnder: 0.6
    readonly property AnimatedImage film: motion.item as AnimatedImage
    readonly property bool filmed: intro !== "" && film?.status !== Image.Error
    readonly property bool ready: picture !== "" && (filmed ? film?.status === Image.Ready : still.status === Image.Ready || still.status === Image.Error)
    property alias shown: alpha.value

    opacity: alpha.value
    scale: size.value
    visible: opacity > 0

    function show(nextPicture: string, nextIntro: string): void {
        clear()
        picture = nextPicture
        introduced = nextIntro !== ""
        intro = Tokens.reducedMotion ? "" : nextIntro
    }
    function clear(): void {
        picture = ""
        intro = ""
        introduced = false
        played = false
    }

    onVisibleChanged: if (!visible && !current && !awaited) clear()

    Spring {
        id: alpha
        feel: Feels.fade
        target: face.current && face.leaving < face.startsUnder ? 1 : 0
    }
    Spring {
        id: size
        feel: Feels.leave
        target: face.current || Tokens.reducedMotion ? 1 : face.away
    }
    Component.onCompleted: {
        alpha.jump(alpha.target)
        size.jump(size.target)
    }

    Image {
        id: still
        anchors.fill: parent
        visible: !face.filmed
        source: face.picture !== "" ? Shell.fileUrl(face.picture) : ""
        sourceSize: Qt.size(Math.ceil(width * Shell.devicePixelRatio(still)), Math.ceil(height * Shell.devicePixelRatio(still)))
        fillMode: Image.PreserveAspectFit
        asynchronous: true
        smooth: true
        cache: false
    }
    Loader {
        id: motion
        anchors.fill: parent
        active: face.intro !== ""
        sourceComponent: AnimatedImage {
            source: Shell.fileUrl(face.intro)
            fillMode: Image.PreserveAspectFit
            cache: false
            mipmap: true
            playing: face.current && face.OnScreen.shown && !face.played
            onCurrentFrameChanged: if (frameCount > 1 && currentFrame === frameCount - 1) face.played = true
        }
    }
}
