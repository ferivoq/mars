pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: adjust

    required property CameraPage page
    readonly property list<string> lightKeys: ["brightness", "shadows"]
    readonly property list<string> colourKeys: ["contrast", "saturation", "skin", "sharpness"]
    readonly property list<string> percentKeys: ["saturation", "contrast"]
    readonly property var labels: ({
        "brightness": ["Brightness", ""],
        "shadows": ["Shadows", "Lifts dark areas without blowing out a window"],
        "contrast": ["Contrast", ""],
        "saturation": ["Saturation", ""],
        "skin": ["Skin tone", "Warms and evens faces only"],
        "sharpness": ["Sharpness", "Left softens, right sharpens and shows more grain"]
    })
    readonly property var warmths: [{ key: -100, name: "Cool" }, { key: 0, name: "Auto" }, { key: 50, name: "Warm" }, { key: 100, name: "Extra warm" }]

    name: "adjust"
    title: "Adjust"

    function shown(key: string, value: real): string {
        const whole = Math.round(value)
        if (percentKeys.includes(key))
            return `${whole}%`
        if (key === "skin")
            return whole === 0 ? "Off" : `${whole}`
        return whole > 0 ? `+${whole}` : whole < 0 ? `−${-whole}` : "0"
    }

    component ValueRow: SliderRow {
        id: valueRow
        required property string modelData
        readonly property var range: adjust.page.ranges[modelData] ?? ({})
        title: adjust.labels[modelData][0]
        sub: adjust.labels[modelData][1]
        from: range.min ?? 0
        to: range.max ?? 1
        step: range.step ?? 1
        position: adjust.page.values[modelData] ?? range.neutral ?? 0
        value: adjust.shown(modelData, snappedValue)
        act: (amount, done) => adjust.page.runFor(`camera.${valueRow.modelData}`, "camera.set", { values: { [valueRow.modelData]: amount } }, done)
    }

    SettingsGroup {
        enabled: adjust.page.effectsOn
        SettingsRow {
            visible: adjust.page.sensorAdjusts
            title: "Warmth"
            sub: "Auto follows the room’s light"
            below: Component {
                Segmented {
                    choices: adjust.warmths
                    chosen: adjust.warmths.some(entry => entry.key === adjust.page.values.warmth) ? adjust.page.values.warmth : null
                    act: (warmth, done) => adjust.page.runFor("camera.warmth", "camera.set", { values: { warmth: warmth } }, done)
                }
            }
        }
        Repeater {
            model: adjust.lightKeys
            ValueRow { visible: modelData !== "shadows" || adjust.page.sensorAdjusts }
        }
    }
    Gap {}
    SettingsGroup {
        enabled: adjust.page.effectsOn
        Repeater {
            model: adjust.colourKeys
            ValueRow {}
        }
    }
    PageNote {
        topPadding: Tokens.pad
        text: "Presets keep these settings. Low light, Mirror and Auto framing stay as they are."
    }
}
