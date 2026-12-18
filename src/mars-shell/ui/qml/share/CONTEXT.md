# qml/share

The screen share picker. Core's side is the `share` module
(`core/daemon/src/modules/share/CONTEXT.md`): one `share` row in `prompts` while an app waits,
answered with `prompt.answer {id, target, remember}` or `prompt.cancel`. DesktopParts opens the
slot when the row appears; the picker closes itself when it goes, whoever ended it.

- No capture of its own. It is a see-through overlay on one screen over the live desktop, so
  what shows is what would be shared. Window frames come from the row (`hypr.overview`'s
  monitor-relative logical rects, bottom to top), so a click takes the topmost window under it.
- A click on a window picks it; a click anywhere else, the Whole screen button or Enter with
  nothing picked, the screen; a drag past 6 px draws an area (one under 8 px a side is dropped).
  Esc steps back: an area being drawn, then the pick, then cancels. Enter in the first 300 ms is
  dropped, so a key still held from the dialog that asked shares nothing. A refused answer (the
  screen went) drops the pick.
- The strip and digits 1-9 show another workspace for real (`hypr.focus_workspace`); core puts
  every screen back when the pick ends, so the ui never restores anything itself. The row's
  `screens` follow, and a chosen window that is no longer offered is dropped.
- With several screens the picker sits on the focused one, and a press on another
  (`OtherScreens`) moves it there and drops the pick: an area is on one screen.
- `remember` starts as core's default (xdph's `--allow-token`) until the switch is touched.
- No requester means core couldn't tie the call to an app: the note says "An app", never a
  guess from the focused window.
- `send share preview` shows a made-up row (three workspaces, an app named) for the rig, which
  has no Hyprland and so no overview to build a real one; its answers only close the picker.
