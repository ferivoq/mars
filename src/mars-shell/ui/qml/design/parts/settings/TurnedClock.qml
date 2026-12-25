pragma ComponentBehavior: Bound
import QtQuick

Row {
    id: clock

    required property int hour
    required property int minute
    property bool turnable: false
    readonly property int minutesPerHour: 60
    readonly property int minutesPerHalfDay: 720
    readonly property string half: Format.halfOfDay(hour, Format.hours24)
    signal turned(int minutes)

    spacing: turnable ? Tokens.controlGap : 0

    TurnedNumber {
        objectName: "clock.hours"
        name: "Hours"
        text: Format.hourDigits(clock.hour, Format.hours24)
        turnable: clock.turnable
        onTurned: steps => clock.turned(steps * clock.minutesPerHour)
    }
    Txt {
        anchors.verticalCenter: parent.verticalCenter
        size: Tokens.turnedClockText
        font.weight: Font.DemiBold
        text: ":"
    }
    TurnedNumber {
        objectName: "clock.minutes"
        name: "Minutes"
        text: Format.two(clock.minute)
        turnable: clock.turnable
        onTurned: steps => clock.turned(steps)
    }
    Txt {
        anchors.verticalCenter: parent.verticalCenter
        visible: clock.half !== "" && !clock.turnable
        leftPadding: Tokens.controlGap
        role: "headline"
        text: clock.half
    }
    Button {
        anchors.verticalCenter: parent.verticalCenter
        visible: clock.half !== "" && clock.turnable
        filled: true
        text: clock.half
        tip: clock.half === "AM" ? "Switch to PM" : "Switch to AM"
        onClicked: clock.turned(clock.half === "AM" ? clock.minutesPerHalfDay : -clock.minutesPerHalfDay)
    }
}
