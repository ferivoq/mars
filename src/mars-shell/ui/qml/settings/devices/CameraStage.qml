pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: stage

    required property CameraPage page
    readonly property bool off: !!page.camera.off
    readonly property bool failed: page.selected?.engine === "failed"
    readonly property string words: off ? "The camera is off"
        : failed ? "The camera didn’t start. Trying again…"
        : Shell.inBrowser ? "The camera stays off in a browser tab. On Mars this is a live preview."
        : "Starting the camera…"

    implicitHeight: preview.height + presetHeader.height + presetGroup.height

    VideoCompare {
        id: preview
        width: Math.min(stage.width, Math.round(stage.page.height * Tokens.previewShare * Tokens.cameraAspect))
        height: Math.round(width / Tokens.cameraAspect)
        x: Math.round((stage.width - width) / 2)
        source: stage.page.hasCamera ? `camera:${stage.page.selected.key}` : ""
        before: "Camera"
        after: "With your look"
    }
    Column {
        anchors.centerIn: preview
        width: preview.width - 2 * Tokens.pad
        spacing: Tokens.pad
        visible: !preview.showing
        Txt {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            color: preview.ink
            text: stage.words
        }
        Button {
            objectName: "camera.on"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: stage.off
            kind: "primary"
            text: "Turn On"
            onClicked: stage.page.run("camera.switch", { on: true }, null)
        }
    }
    Header { id: presetHeader; y: preview.height; text: "Preset" }
    SettingsGroup {
        id: presetGroup
        y: presetHeader.y + presetHeader.height
        enabled: stage.page.effectsOn
        PresetRow {
            objectName: "camera.preset"
            prefix: "camera"
            subjectKey: stage.page.selected?.key ?? ""
            menu: stage.page.pageMenu
            toast: stage.page.undoToast
            builtIn: stage.page.presets.filter(preset => !preset.own).map(preset => ({ key: preset.name, name: preset.name }))
            own: stage.page.presets.filter(preset => preset.own).map(preset => preset.name)
            chosen: stage.page.camera.preset ?? ""
            edited: !!stage.page.camera.edited
            undoable: !!stage.page.camera.undoable
        }
    }
}
