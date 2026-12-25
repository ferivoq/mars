pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: updateProgress

    required property var job

    spacing: Tokens.controlGap

    Item {
        width: updateProgress.width
        implicitHeight: Math.max(stage.implicitHeight, cancel.implicitHeight)

        Txt {
            id: stage
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, cancel.x - Tokens.storeGap)
            role: "sub"
            num: true
            elide: Text.ElideRight
            text: Format.storeStage(updateProgress.job)
        }
        Button {
            id: cancel
            x: parent.width - width
            anchors.verticalCenter: parent.verticalCenter
            enabled: updateProgress.job.cancellable === true
            text: "Cancel"
            onClicked: Core.call("store.cancel", { job: updateProgress.job.id }, Core.logged("store: cancel"))
        }
    }
    ProgressLine {
        width: updateProgress.width
        progress: updateProgress.job.fraction ?? 0
    }
}
