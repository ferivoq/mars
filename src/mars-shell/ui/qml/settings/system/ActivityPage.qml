pragma ComponentBehavior: Bound
import QtQuick

ActivityView {
    id: page

    readonly property bool seen: OnScreen.shown

    live: seen
    fresh: false
    onSeenChanged: fresh = false

    Topic {
        id: activityTopic
        name: page.seen ? "activity" : ""
        onChanged: {
            if (!activityTopic.ready)
                return
            page.activity = activityTopic.data
            page.fresh = page.seen
        }
    }
}
