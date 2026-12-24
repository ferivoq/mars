pragma ComponentBehavior: Bound
import QtQuick

SettingsGroup {
    id: group

    required property SettingsPage page
    readonly property bool stayAwake: !!awakeTopic.data.on
    readonly property var holds: inhibitorsTopic.data.held ?? []
    readonly property string awakeTitle: "Stay Awake is on"
    readonly property string holdsTitle: "Sleep is waiting"
    readonly property real until: awakeTopic.data.until ?? 0

    visible: stayAwake || holds.length > 0

    Topic { id: awakeTopic; name: "power.awake" }
    Topic { id: inhibitorsTopic; name: "power.inhibitors" }
    InFlight { id: ending }

    SettingsRow {
        objectName: "lock.awake"
        visible: group.stayAwake
        title: group.awakeTitle
        sub: `${group.until > 0 ? `Until ${Format.timeOfDay(new Date(group.until * 1000))}` : "Until you turn it off"}, it won’t lock or sleep by itself`
        trail: Component {
            Button {
                text: "Turn Off"
                filled: true
                enabled: !ending.running
                onClicked: ending.run("", done => group.page.run("power.awake", { on: false }, done))
            }
        }
    }
    SettingsRow {
        objectName: "lock.holds"
        visible: group.holds.length > 0
        title: group.holdsTitle
        sub: group.holds.map(hold => hold.why).join(" · ")
    }
}
