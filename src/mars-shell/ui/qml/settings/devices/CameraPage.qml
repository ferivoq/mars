pragma ComponentBehavior: Bound
import QtQuick

SettingsPage {
    id: page

    readonly property var camera: cameraTopic.data
    readonly property var cameras: camera.cameras ?? []
    readonly property var selected: cameras.find(entry => entry.key === camera.selected) ?? null
    readonly property bool hasCamera: selected !== null
    readonly property string linkedPrefix: "link:"
    readonly property string linkedDevice: selected?.kind === "link" ? selected.key.slice(linkedPrefix.length) : ""
    readonly property var linkedLens: lensesTopic.data[linkedDevice] ?? null
    readonly property var lensNames: ({ "front": "Front", "back": "Back" })
    readonly property bool builtInSelected: selected?.kind === "builtin"
    readonly property bool sensorAdjusts: builtInSelected && selected.engine !== "libcamera"
    readonly property bool effectsOn: !!selected?.effects
    readonly property string framing: selected?.framing ?? "off"
    readonly property var flags: camera.flags ?? ({})
    readonly property var presets: camera.presets ?? []
    readonly property var ranges: camera.ranges ?? ({})
    readonly property var values: camera.values ?? ({})
    readonly property bool known: camera.ranges !== undefined
    readonly property var otherApps: selected?.apps ?? []
    readonly property alias pageMenu: menu
    readonly property alias undoToast: toast
    readonly property real stageTop: Math.max(headTop, adjustPage.bodyTop)
    readonly property real stageBottom: stageTop + (hasCamera ? stage.height : 0)

    function listed(names: var): string {
        return names.length === 1 ? names[0] : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`
    }
    function setFlag(flag: string, on: bool, done: var): void {
        runFor(`camera.${flag}`, "camera.set", { [flag]: on }, done)
    }

    Topic { id: cameraTopic; name: "camera" }
    Topic { id: lensesTopic; name: page.linkedDevice !== "" ? "link.lenses" : "" }

    head: Item {
        width: parent.width
        height: page.hasCamera ? page.stageBottom - page.headTop : 0
    }
    aside: [
        CameraStage {
            id: stage
            page: page
            x: page.inset
            y: page.stageTop
            width: page.contentWidth
            height: implicitHeight
            visible: page.hasCamera && page.known
        },
        UndoToast {
            id: toast
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: Tokens.saveBarLift
        },
        Menu { id: menu }
    ]
    subpages: CameraAdjustPage {
        id: adjustPage
        page: page
        headRoom: Math.max(0, page.stageBottom - bodyTop)
    }

    listShown: page.known
    onHasCameraChanged: if (!hasCamera) showMain()

    Gap {}
    EmptyState {
        visible: !page.hasCamera
        glyph: Tokens.glyphCamera
        text: page.camera.service ? "No camera is connected." : "The camera service isn’t running, so cameras can’t be shown."
    }
    SettingsGroup {
        visible: page.hasCamera
        SettingsRow {
            visible: page.cameras.length > 1
            title: "Camera"
            below: Component {
                Segmented {
                    choices: page.cameras.map(entry => ({ key: entry.key, name: entry.name }))
                    chosen: page.selected?.key ?? null
                    act: (key, done) => page.runFor("camera.select", "camera.select", { key: key }, done)
                }
            }
        }
        SettingsRow {
            visible: (page.linkedLens?.lenses.length ?? 0) > 1
            title: "Lens"
            below: Component {
                Segmented {
                    choices: (page.linkedLens?.lenses ?? []).map(lens => ({ key: lens, name: page.lensNames[lens] ?? lens }))
                    chosen: page.linkedLens?.lens ?? null
                    act: (lens, done) => page.runFor("link.lens", "link.lens", { key: page.linkedDevice, lens: lens }, done)
                }
            }
        }
        SettingsRow {
            enabled: page.effectsOn && page.framing !== "unavailable"
            title: "Auto framing"
            sub: page.framing === "unavailable" ? "Not available: its face finder isn’t installed" : "Keeps the people in view centred"
            trail: Component {
                Switch {
                    checked: page.framing !== "unavailable" && !!page.flags.framing
                    act: (on, done) => page.setFlag("framing", on, done)
                }
            }
        }
        SettingsRow {
            visible: page.linkedDevice === ""
            enabled: page.effectsOn
            title: "Low light"
            sub: page.builtInSelected ? "Less grain in a dim room. Movement can look less smooth." : "Less grain in a dim room"
            trail: Component {
                Switch {
                    checked: !!page.flags.low_light
                    act: (on, done) => page.setFlag("low_light", on, done)
                }
            }
        }
        SettingsRow {
            enabled: page.effectsOn
            title: "Mirror"
            sub: "Flips the picture for every app"
            trail: Component {
                Switch {
                    checked: !!page.flags.mirror
                    act: (on, done) => page.setFlag("mirror", on, done)
                }
            }
        }
    }
    Gap { visible: page.hasCamera }
    SettingsGroup {
        visible: page.hasCamera
        SettingsRow {
            objectName: "camera.adjust"
            enabled: page.effectsOn
            title: "Adjust"
            sub: page.sensorAdjusts ? "Warmth, brightness, contrast, sharpness" : "Brightness, contrast, sharpness"
            chevron: true
            clickable: true
            onClicked: page.enter("adjust")
        }
    }
    Gap { visible: page.hasCamera }
    SettingsGroup {
        visible: page.hasCamera
        SettingsRow {
            title: "Effects"
            sub: page.effectsOn ? "For every app that uses the camera" : "Off: apps get the camera’s own picture"
            trail: Component {
                Switch {
                    checked: !!page.flags.effects
                    act: (on, done) => page.setFlag("effects", on, done)
                }
            }
        }
    }
    PageNote {
        visible: page.hasCamera && page.otherApps.length > 0
        topPadding: Tokens.pad
        text: visible ? `${page.listed(page.otherApps)} ${page.otherApps.length === 1 ? "is" : "are"} also using the camera` : ""
    }
}
