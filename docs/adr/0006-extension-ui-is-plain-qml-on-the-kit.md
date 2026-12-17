# Extension UI is plain QML on the Kit

An extension's bar item and panel must look and move like the rest of the shell. They are plain
`.qml` files in its package, loaded by mars-ui only when shown, importing only `QtQuick` and
`Mars.Kit` (the public, versioned part of the design system); their calls go through an object
scoped to the extension. The package build rejects any other import, and extension QML gets no
network, no opening of links and no files outside its folder.

These limits are advisory: QML runs inside mars-ui and cannot be sandboxed. That is accepted
while every extension is Mars's own. A third-party extension's UI will be declarative (rows,
toggles and labels that mars-ui draws), so none of its code runs in mars-ui.

The losing options: a compiled QML plugin per extension (rebuilt for every Qt and mars-ui
update, and no safer); an extension drawing its own surface (Wayland can't place it in the bar,
and it loses the shared motion and glass).

Status: accepted, 2026-12-17.
