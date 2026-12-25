pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: discs

    required property AccessoryState accessory
    required property string control
    required property var choice
    required property var glyphs
    property string otherwise

    readonly property var shown: held.shown
    readonly property var choices: choice ? choice.options.map(option => ({ key: option.key, name: option.name, glyph: discs.glyphs[option.key] ?? discs.otherwise })) : []

    width: parent ? parent.width : implicitWidth
    visible: !!choice
    topPadding: Tokens.cardPad
    bottomPadding: Tokens.cardPad
    spacing: Tokens.gap

    HeldPick {
        id: held
        oneAtATime: true
        inEffect: discs.choice ? discs.choice.chosen : null
    }

    RoundChoices {
        objectName: discs.accessory.objectPrefix + "." + discs.control
        x: Tokens.pad
        width: parent.width - 2 * Tokens.pad
        choices: discs.choices
        chosen: held.shown
        onPicked: key => held.choose(key, (asked, done) => discs.accessory.change(discs.control, asked, done))
    }
    Txt {
        x: Tokens.pad
        width: parent.width - 2 * Tokens.pad
        visible: text !== ""
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        role: "danger"
        text: discs.accessory.trouble(discs.control)
    }
}
