# qml/share

The screen share picker. Core's side is the `share` module
(`core/daemon/src/modules/share/CONTEXT.md`): one `share` row in `prompts` while an app waits,
answered with `prompt.answer {id, target, remember}` or `prompt.cancel`. DesktopParts opens the
slot when the row appears; the picker closes itself when it goes, whoever ended it.

- No capture of its own. It is a see-through overlay on one screen over the live desktop, so
  what shows is what would be shared. Window frames come from the row (`hypr.overview`'s
  monitor-relative logical rects, bottom to top), so a click takes the topmost window under it.
- A click on a window shares it at once: its hover frame already shows what goes out. A click
  anywhere else, the Whole screen button or Enter with nothing picked, picks the screen; a drag
  past 6 px draws an area (one under 8 px a side is dropped). The screen and an area wait for
  Share or Enter, since a stray click or a first try at an area would show too much.
  Esc steps back: an area being drawn, then the pick, then cancels; it also spends a press still
  held, so letting go after it shares nothing. Enter or a window click in the first 300 ms only
  picks, so a key or click still held from the dialog that asked shares nothing. A refused answer
  (the screen went) drops the pick. The pills take every press on them, rim included, so none
  falls through to the window under them.
- The strip and a workspace's own key (the row's `key`, as the overview types it) show another
  workspace for real (`hypr.focus_workspace`); core puts
  every screen back when the pick ends, so the ui never restores anything itself. The row's
  `screens` follow, and a chosen window that is no longer offered is dropped.
- With several screens the picker sits on the focused one, and a press on another
  (`OtherScreens`) moves it there and drops the pick: an area is on one screen.
- `remember` starts as core's default (xdph's `--allow-token`) until the switch is touched. The
  switch shows before anything is picked, since a window click shares at once.
- No requester means core couldn't tie the call to an app: the note says "An app", never a
  guess from the focused window.
- `send share preview` shows a made-up row (three workspaces, an app named) for the rig, which
  has no Hyprland and so no overview to build a real one; its answers only close the picker.
