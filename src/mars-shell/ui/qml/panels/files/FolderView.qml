pragma ComponentBehavior: Bound
import QtQuick

Item {
    required property FileBrowser browser
    property int across: 1
    property CellsView cells: null

    function reveal(index: int): void {}
    function itemAt(index: int): Item { return null }
    function cellsUnder(at: point): CellsView { return null }
    function folderUnder(at: point): string { return browser.folder }
    function key(event: KeyEvent): bool { return false }
}
