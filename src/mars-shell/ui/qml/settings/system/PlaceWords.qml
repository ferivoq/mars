pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: words

    required property date date
    required property string place
    required property bool byHand
    required property bool turned
    required property bool sending
    signal dayTurned(int days)
    signal setAsked()
    signal dismissed()

    readonly property date widestDate: new Date(2026, 8, 30)

    spacing: Tokens.controlGap

    TextMetrics {
        id: widest
        font: dateText.font
        text: Qt.formatDate(words.widestDate, Format.weekdayYearPattern)
    }
    Row {
        width: parent.width
        spacing: Tokens.controlGap
        GlyphButton {
            anchors.verticalCenter: parent.verticalCenter
            visible: words.byHand
            enabled: !words.sending
            glyph: Tokens.glyphBack
            tip: "Day before"
            onClicked: words.dayTurned(-1)
        }
        Txt {
            id: dateText
            width: words.byHand ? widest.width : implicitWidth
            horizontalAlignment: words.byHand ? Text.AlignHCenter : Text.AlignLeft
            anchors.verticalCenter: parent.verticalCenter
            role: "title"
            num: true
            text: Qt.formatDate(words.date, words.byHand ? Format.weekdayYearPattern : Format.weekdayPattern)
        }
        GlyphButton {
            anchors.verticalCenter: parent.verticalCenter
            visible: words.byHand
            enabled: !words.sending
            glyph: Tokens.glyphNext
            tip: "Day after"
            onClicked: words.dayTurned(1)
        }
    }
    Txt {
        width: parent.width
        visible: !words.turned
        role: "sub"
        elide: Text.ElideRight
        text: words.byHand ? "Scroll or drag to turn the clock" : words.place
    }
    Row {
        visible: words.turned
        spacing: Tokens.controlGap
        Button {
            kind: "primary"
            text: "Set Clock"
            enabled: !words.sending
            onClicked: words.setAsked()
        }
        Button {
            filled: true
            text: "Cancel"
            enabled: !words.sending
            onClicked: words.dismissed()
        }
    }
}
