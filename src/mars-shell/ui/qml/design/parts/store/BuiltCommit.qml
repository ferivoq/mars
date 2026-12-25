pragma ComponentBehavior: Bound
import QtQuick

Txt {
    property string commit

    visible: commit !== ""
    role: "caption"
    elide: Text.ElideMiddle
    text: `This is exactly what gets built: commit ${commit}`
}
