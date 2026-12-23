# qml/settings/system

Settings pages under the System heading. Activity's notes are in `activity/CONTEXT.md`;
About and Play are in `../CONTEXT.md`, About's Update History below.

- Update History (`UpdateHistory.qml`, core `history`, the undo points mars-undo keeps): About
  follows the topic; its hero's "Updated" line is the topic's `updated` (the last system
  update), and the Software facts call the deploy date "Mars updated" so the two don't read as
  one. The "Update History…" row opens the list, a `WindowDialog` as Arrangement's
  Advanced is. The words for every row, question and state live once in `UpdateHistoryState`,
  as `SecureBootState` does for Secure Boot. Rows come in core's order (newest first), kept per
  point number (`KeyOrder`), so a publish (pacman's lock, a re-read) never remakes a row under
  an open question and the confirm hands focus back to the row it came from. A row's button
  names `undoes`, the updates picking it undoes; the newest names its kind ("Undo Installing
  Steam…"), and a "Before you undid it" row names `redoes` ("Redo 2 Updates…"), whose question
  says what comes back. While an undo is armed (`undoing`) no row
  has a button, the "Before you undid it" point made for it (`undoing.before`) is left out, and
  `UndoingRow` (in About and the list) offers Restart Now (`RestartAsk`, as Secure Boot's restart
  is; off while Don't Undo runs; a refusal goes to its owner through `restartFailed`) and Don't Undo (`history.cancel`, no
  password). A `blocked` reason
  is one line and takes the buttons away. The question is `ConfirmDialog.askWithAlternative`:
  Undo and Restart sends `history.undo_to` and then `session.reboot`, At Next Restart only the
  first. At Next Restart is the default (Enter), and the words end with Restart Now's "Save
  your work first." The password ask is core's polkit agent; a refusal is core's line under
  the list.

- Date & Language (`system/RegionPage.qml`, core `region`, INTERFACE 3.25b): `region.read` when
  the page is made (and on reconnect) fills network time, which the topic doesn't carry until
  then. Time zone, Language and Formats each open into a search over a catalog fetched on first
  open and kept for the page's life; only the first `matchesShown` matches are made, so typing
  never makes hundreds of rows. A time zone or network time change may bring the password ask;
  a language change makes missing locales (seconds each), then brings the password ask, while
  its row stays busy.

- Extensions (`ExtensionsPage`, core `ext`, INTERFACE 3.25i): one row per installed
  extension in core's order, made by index. Its package name is the row's `package`, never built
  in QML; its icon is the theme icon of that name (the package installs it into hicolor), the
  puzzle glyph when the theme has none. The summary is the sub line while the row is closed and
  the detail's first line while it is open, never both. The switch is
  `ext.switch`, its own `runFor` thing (`ext.ID`); Activity switches the same extension through
  `activity.feature`, which core hands to `ext.switch`, so the two never disagree. What it may
  use is the manifest's `uses`, named in plain words by `ExtensionUses` (one table; a name
  missing from it shows as written) in the row's detail.
- Remove shows only while `store.app/pkg:mars-ext-ID` says `removable` (followed while the page
  is on screen), and asks first under the button. While one removal is asked or runs, the other
  rows' Remove is blocked ("Another removal is under way"). It is the Store's flow (`ExtensionRemoval`:
  `store.plan {kind: packages, title: NAME, remove: [mars-ext-ID]}` through `PlanFlow.askWith`,
  `jobTitles` being every installed extension's name), as Drivers does. It is `kind: packages`,
  not `kind: remove` with a `pkg:` id: a packages job is found again by its title, so a Settings
  window opened mid-job (or after Settings restarts) still shows and ends its removal. Once pacman takes the
  folder away core restarts itself, so the row goes with the new `ext` topic, not with the job's
  end; a job's failure is the page's banner (`ext.remove`).
- "Get Extensions" (beside the page title, there with or without extensions) is
  `store.open {page: "extensions"}`.
