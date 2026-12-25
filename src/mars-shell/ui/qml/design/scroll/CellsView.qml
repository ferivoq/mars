pragma ComponentBehavior: Bound
import QtQuick

Item {
    property Flickable flick: null
    property int across: 1

    function cellsAt(x: real, y: real): var { return null }
}
