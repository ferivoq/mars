pragma ComponentBehavior: Bound
import QtQuick

SettingsSubpage {
    id: zero

    required property var icons
    required property var chosen
    required property var runFor

    name: "zero_icon"
    title: "Workspace 0 icon"

    SettingsGroup {
        SettingsRow {
            title: "Icon"
            sub: "Shown for workspace 0 while numbers start at 0."
            below: Component {
                GlyphChoices {
                    choices: zero.icons
                    chosen: zero.chosen
                    act: (key, done) => zero.runFor("bar.zero_icon", "bar.set", { zero_icon: key }, done)
                }
            }
        }
    }
}
