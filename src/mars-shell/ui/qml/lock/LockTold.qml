pragma ComponentBehavior: Bound
import QtQuick

LockNotes {
    id: told

    required property bool following
    readonly property bool showsMusic: choices.music !== false
    readonly property var choices: idleTopic.data.lock_screen ?? ({})
    readonly property var reasons: (awakeTopic.data.on ? [{ why: "Stay Awake" }] : []).concat(inhibitorsTopic.data.held ?? [])

    ownText: choices.message ?? ""
    awakeBecause: reasons[0]?.why ?? ""
    awakeIcon: reasons[0]?.icon ?? ""
    awakeMore: Math.max(0, reasons.length - 1)
    notifications: choices.notifications && !notifyTopic.data.dnd ? notifyTopic.data.while_locked ?? 0 : 0

    property Topic idleTopic: Topic { name: "idle" }
    property Topic awakeTopic: Topic { name: told.following ? "power.awake" : "" }
    property Topic inhibitorsTopic: Topic { name: told.following ? "power.inhibitors" : "" }
    property Topic notifyTopic: Topic { name: told.following ? "notify" : "" }
}
