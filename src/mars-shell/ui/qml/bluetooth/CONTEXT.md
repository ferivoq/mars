# qml/bluetooth

The Bluetooth panel and the nearby card. Core's side is `core/daemon/src/modules/bluetooth/CONTEXT.md`;
the extensions' is `ext` (INTERFACE 3.25i).

## A device's Controls page

A paired row whose `product.extension` names an extension gets a gear while it is connected or on its cable (`wired`), and
its details a Controls row. Both open the `controls` page (`DeviceControls`), which shows that extension's part with
`layer = "device"` when the extension is installed and on, and otherwise offers to get it or turn
it on.

What the extension's file is promised:

- `device`, a `bluetooth.devices` row (INTERFACE 3.8: `id`, `name`, `address`, `connected`,
  `battery`, `product`...). It is bound once, before the file's first binding runs (a
  `Qt.binding` among `Loader.setSource`'s first values, so `required property var device` works
  and it follows the row with no second assignment). It is never null. It
  may be a paired device that isn't connected, it may become another device of the same
  extension without the file being loaded again, and for a moment it may be the last row of a
  device that has just gone. A file with no `device` property still loads: Qt logs that the
  value couldn't be set.
- The page's width. Its height is its own `implicitHeight`; past the panel's list height the
  panel scrolls it, so the file brings no scroller of its own. The title (the device's name) and
  the way back are the panel's.
- Rows built from the `Accessory*` parts of the Kit (`qml/design/parts/accessory/CONTEXT.md`): the
  device's entry and calls, switches, levels, lists and the battery line; the page keeps its layout and words.
- Its own `Pages`, folded into the panel's nav bar (the Controls page has `holdsNested`:
  `qml/design/CONTEXT.md`, "Card frame, headers, empty and error states"). A subpage's title
  and Back show there, Back to the file's first page reads "Controls" (the page's `backName`:
  the device's name would leave the title no room), each subpage opens at the top of the
  panel's scroll, and the file is on its first page again when Controls is next entered. Only
  one `Pages` folds.
- It is made when the page comes on screen (asynchronously, so the page is empty for a frame or
  two first) and destroyed when the page has left, so it keeps nothing between visits.
  `Extension {}` works in it as in any part (`ui/kit/CONTEXT.md`), and it is built from the
  Kit's parts alone.

What the code can't show:

- `ui.open {panel: "bluetooth", args: [DEVICE_ID]}` opens the panel on that device's Controls page,
  as its gear does (Settings > Extensions, Open Controls: core `ext.open`); with no id it opens on
  the list.
- Core restarts itself once an install's job has ended, and a topic followed across a restart can
  come back as a placeholder, empty and not ready, before its module publishes
  (`ui/src/core/CONTEXT.md`). So the panel leaves a device's pages only when `bluetooth` and
  `bluetooth.devices` are both ready and the device is gone, and the Controls page keeps the last
  row it had.
- Get is `PlanFlow.ask("install", "pkg:mars-ext-ID")`; a `pkg:` id needs no catalog. Its flow is
  told `ownsEveryJob: false`, so the only job it shows, ends and dismisses is the one its own
  `store.run` started (`qml/store/CONTEXT.md`, "Plans and jobs"): no title or `apps` is
  compared, and a job that ended before Get was pressed is never its own.
- "Installing" ends with the job (`ourJobEnded`), never with `ext` listing the package: a failed
  job shows its problem with Get again, a canceled one goes back to Get. Core restarts only
  after the job has ended, so a done job leaves a gap before `ext` has the extension; through it
  (`fetched`) the page says the extension is installed, or the job's notice, with no Get. If the
  extension never comes, that is what stays. `fetched` also keeps the view through the restart's
  placeholder topic. A job whose end is seen when `ext` already lists the extension sets no
  `fetched`: the extension's arrival is what clears it, and that has passed.
- `store.job` is followed while the Get view is on screen, before anything is pressed: following
  it is what makes core run the Store's backend, and `store.plan` answers `unavailable` without
  one.
