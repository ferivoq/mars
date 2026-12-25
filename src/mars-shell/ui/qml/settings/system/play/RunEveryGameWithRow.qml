pragma ComponentBehavior: Bound
import QtQuick

PictureRow {
    id: row

    key: "run_with"
    title: "Run Windows games with"
    words: "Proton lets them play on Linux. Try another if a game won’t start."
    choices: rows.facts.toolsForEveryGame()
    chosen: rows.tool
    act: (tool, done) => rows.changes.runWith(null, tool === rows.facts.steamsOwn ? null : tool, done)
}
