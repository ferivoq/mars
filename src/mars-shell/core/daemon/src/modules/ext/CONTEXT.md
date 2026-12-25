# ext: the installed extensions

Words: Extension, Manifest, Trigger, Hook (src/mars-shell/GLOSSARY.md). Decisions: docs/adr/0004
(pacman packages), 0005 (a unit core starts, on a socket core makes), 0007 (topics, commands and
hooks). The wire: INTERFACE 3.25i; an extension's program links `core/mars-ext` for it.

## Where an extension is

- Its manifest: `$MARS_PREFIX/share/mars/extensions/ID/manifest.toml`, the folder's name is its
  id. Read once when core starts: topics are declared once per core start, so a live core
  restarts itself (`mars-core.service`, `installs.rs`) when the set of manifests differs from
  the one it started with. First the module's own loop ends each removed one's link and stops
  its units (the watcher waits for that): a link left running would reconnect and start the
  socket again, and the next core would never stop it. It looks again 2 s
  after the last change of the extensions folder's entries (`StateFileWatch::any_entry`, which
  also follows the folder coming into being) or the end of a pacman transaction (`db.lck`
  going): an upgrade rewrites `ID/manifest.toml` in place, and a new folder may come before its
  manifest; a transaction that changed no manifest goes no further. A pacman lock that can no
  longer be watched leaves the folder watch alone. While `store.job` holds a job that hasn't ended and the Store's backend is `ready`,
  the restart waits for it: the job survives the restart, but Settings would miss its end. A
  manifest that doesn't read leaves only its own extension out (logged).
- Its program: `$MARS_PREFIX/lib/mars/extensions/ID/run`, started by `mars-ext@ID.service`.
- Its socket: `%t/mars-ext/ID.sock`, held by `mars-ext@ID.socket`. Connecting to it is the
  start (systemd starts the service on the first connection). When the socket isn't there,
  core starts the socket unit once and connects again.
- Its units are named with the id's dashes escaped as `systemd-escape` does
  (`mars-ext@my\x2dnotes.service`, `link::unit_instance`; an id holds only a-z, 0-9 and -,
  so no other character needs it): a dash in a unit or slice name means nesting to systemd, so the
  template's `%i` (escaped) names units and its slice and `%I` (the plain id) names paths. The
  `ext` topic publishes each one's `unit`, `slice` and `package`, so no other module rebuilds
  those names.

## On and off

`[extensions] off` in settings.toml lists the ids switched off (`ext.switch`; Activity's
`activity.feature` for an extension's surface hands over to it, which is why an extension may
not use `activity.feature`, nor any `ext.*`). An off extension gets no connection, so it is
never started, hooked or told anything; its topics were emptied when its link closed (Waking).
Switching off writes
the list first (a failed write changes nothing), then closes the link: its sender goes, so the
commands already queued are passed on and the session ends as `Removed`; a link still running
after 2 s is cut. Only then are `mars-ext@ID.service` and its socket stopped, by a live core
only, so no reconnect can start them again; each stop job is waited for (at most 10 s), so a
quick on again can't meet a stop still queued. A unit that can't be stopped (no user manager) is
logged and the switch still counts: core starts an extension's socket only by connecting, so it
stays down from the next login on. Each extension runs in `app-mars\x2dextensions-ID.slice`
(a child of `app-mars\x2dextensions.slice`), which is how Activity counts it apart.

## Waking

- `while-on` and `triggers` are connected once when core starts, so each can publish what it
  has. `devices` is connected only while a device of its own is.
- `while-on`: connected again whenever its connection ends: at once after a run of 30 s or more,
  otherwise after 1 s, 5 s, 30 s, 2 min, then every 5 min (also when it didn't start), or at
  once for a command. systemd's own start limits still apply under that.
- `triggers`: after its connection ends, core watches the trigger folders (made when missing)
  and connects again at the first change in one, or when a command for it comes. A watched
  folder deleted or moved away is made and watched again at its path, which wakes nothing. While
  connected the changes are its own business, but one during a run means one more run after it;
  runs that keep ending in such a re-run wait the same 1 s, 5 s, 30 s... between them, and a run
  with no change during it resets that. A folder that can't be watched is logged and the rest
  still wake it.
- `devices`: connected while any row of `bluetooth.devices` has `connected: true` (or `wired:
  true`, a paired controller on its cable) and a
  `product.extension` equal to its id (the mars-devices list names an extension per product, so
  such an extension takes one of those ids); several such devices share the one connection.
  When the last goes core waits 30 s (`DEVICE_GONE_GRACE`, `own_devices.rs`) and closes the
  connection only if none came back by then: earbuds going in and out of their case would
  otherwise start the program each time, and `mars-ext@.service` allows 5 starts in 60 s
  (`StartLimitBurst`). The program exits on reading the connection's end; core stops no unit
  for that. During those 30 s the connection is as before, commands included. While a device is
  connected it is kept up as `while-on` is (the same waits). A program that stops while none
  is (the topic is read again at that moment, the 30 s aside) has not failed: nothing is
  counted, nothing is waited for, and the next start is the next device. With none and no
  connection a command wakes nothing and is refused (`unavailable`, "NAME has no device
  connected"). Its manifest must name `bluetooth.devices` in `[uses] topics`, which is how the
  program learns which devices are its own, and may have no hooks. The link follows the topic
  with `Hub::follow` (`own_devices.rs`): no client, nothing held open, a read only when the
  topic changes. Without the bluetooth module the topic never comes and it never wakes.
- A pause before a retry ends early only for a command, never for a trigger; a `devices`
  extension's also ends once its last device has been gone for the 30 s, and the next start
  waits for a device.
- When a connection ends, whatever ended it (the program exiting, a crash, the last device
  gone, switched off, a link cut), core empties every topic the extension had published: `{}`
  for a state, `[]` for a list (`Session`'s drop). No value outlasts the run that published it,
  so a reconnect never shows the last run's. A topic never published stays unpublished
  (`ready: false`).
- `ext.status` says a row's news (`row_status.rs`): `stopped` from the fourth failure in a row (the
  pause before the next try is then 2 min, long enough for someone to notice), and the line the
  program publishes as its own `status`. It is a topic of its own because mars-ui builds every
  extension's parts from the `ext` list, so a change there closes an open extension panel. A
  `status` with no `text` says nothing here. Only the newest news is kept and it is published at
  most every 250 ms, so a program that writes its status in a loop costs the UI nothing. A
  `triggers` extension is never `stopped`: it ends after each run and has no try to wait for.
- `ext.restart` counts its first try as the last one before `stopped`, so an extension that is
  still broken says so at once instead of looking fine for a minute. It also resets the units'
  failures: systemd refuses a start past `StartLimitBurst` until then.

## What core checks

- Only `ext.ID.NAME` topics the manifest's `[topics]` names, in its kind (state: an object,
  list: an array); anything else is logged and dropped.
- Only verbs in `commands` reach it (`unknown` otherwise); only `[uses] commands` go from it to
  core (`denied` otherwise, answered on the wire). A manifest may not name an `ext.*` command:
  extensions don't call each other.
- Each connection is a `ctl` client of the hub of its own (`Hub::add_client`), and its calls to
  core come from that client (`Hub::ask_from`), never as core's own (client 0, `role: None`,
  which modules such as capture trust). Their args must be an object.
- A live core refuses every role to a peer in a `mars-ext@` unit (`role_check.rs`), and the unit
  can't see `%t/mars`, `%t/mars-dev`, `%t/mars-shell`, the front door `%t/mars-shell.sock` (a file
  of its own in `%t`) or `%t/mars-ext`. That keeps an honest extension to its socket; it is no
  wall against a hostile one (the user's bus, `systemd-run`, its own cgroup and the home folder
  are all open to it) until mars-box (`docs/EXTENSIONS-PUBLIC.md`). Other daemons' sockets in `%t` (mars-caret,
  mars-nightlight, mars-dictate) stay visible too. An unreadable `/proc/PID/cgroup` counts as an
  extension's.
- A line is at most 16 MiB (`util::lines`); a write to it that doesn't finish in 5 s (it stopped
  reading) ends the session.
- Inside one connection the extension is trusted with its own names only; any process of the
  user may connect to `%t/mars-ext/ID.sock` and speak as that extension, which gains it nothing
  over being a `ctl`.

## Its UI parts

`[[ui]] name, file, layer` (`layer` `bar` with `run = "start" | "end"` (start when left out) and `at = "first" | "last"` (last), `panel`, `card` or `device`) name
QML files beside the manifest (a bare name, `[A-Za-z][A-Za-z0-9_-]*.qml`, so nothing outside its
folder); at most one is on the bar. The `ext` topic lists every installed extension's parts with
those files' whole paths; the ui loads them. The bar part's surface is `ext.ID`, the extension's
id in the bar's default order (bar/CONTEXT.md, "Item runs"); a panel's or card's is
`ext.ID.NAME` (PanelSlot gives it that `name`, whatever the file says; a card is kept warm), so
`toggle ext.ID.panel` opens it and `ui.shown` tells the extension. No built-in id has a dot, so
none can clash. A `device` part is the page of one Bluetooth device whose product names this
extension: the Bluetooth panel loads it for that device, it is no panel of its own, and core only
lists it (its surface is `ext.ID.NAME` too, so the ui can tell the extension when it is shown);
only a `wake = "devices"` manifest may have one. Settings > Bar draws an extension's item as its
stand-in. The topic is published on dev cores too: it starts nothing.

## Hooks and followed topics

- `[hooks] "POINT" = { KEY = [...] }`: each hook point (`hooks.rs`) names the keys that narrow
  what it sends, and a manifest must give each at least one value (`notify.incoming`: `apps`,
  matched against a notification's app name or desktop id, case aside), so an extension sees
  only what it named. Hooks belong to a live connection: hooked when it starts, unhooked when it
  ends, so an extension that isn't running is skipped, not started; a manifest with hooks must say
  `wake = "while-on"`, since waking a program takes longer than a hook is waited for. A hook asked
  but answered too late is forgotten at the next ask.
- `[uses] topics`: core topics (never `ext` or `ext.*`) sent whole on connecting and after each
  change. The session's own client watches them (`Hub::watch`), which counts as following: a topic
  made only while followed is made, and one with arguments is opened. A name core lacks is left out,
  with a warning.
- An extension that names `bluetooth.devices`, whatever its `wake`, is told it under that name
  with only the rows whose `product.extension` is its id (`own_devices::rows_of`), connected or
  not, and only when those rows changed: the names and addresses of every other device nearby
  stay in core. The manifest names the whole topic all the same, and so does the `ext` topic's
  `uses`.

## The offer of a device's extension

A connected `bluetooth.devices` row whose `product.extension` names no installed extension gets
one notification, once ever per device address (`offers.rs`): "Controls for PRODUCT", whose Get
button and body click (`ext.offer_answered`, key `get` or `default`; any other is `bad_request`)
open the Bluetooth panel (the ui event `ui.open {panel: "bluetooth"}`), where the device's gear
leads to the install; the answer doesn't say which device, so no page is opened in it. Core
doesn't know what an extension adds, so the words name only the product. One switched off is
installed and is not offered; one whose manifest doesn't read is not installed here. The
addresses notify took a note for are kept in `$XDG_STATE_HOME/mars/bluetooth-extension-offered`,
one per line, read once per core start (`util::offered_record`, the record drivers' offers use
too); when that file can't be read nothing is offered until the next start, so nobody is asked
twice. A note notify didn't take is tried again at the topic's next change. An offered device's
address goes into that file and nowhere else: logs name the product, and the note's key is the
extension's id (the command log prints a post's args at debug), so the note for a second device
of one extension replaces the first's. It follows the topic as the `devices` links do and runs
inside the module's own task, on an acting core only.

## Shown

The surfaces in `ui.shown` named `ext.ID` or `ext.ID.*` are told to it on connecting and on every
change (`{"tell": {"shown": [...]}}`), so it can read what only a shown panel needs.

A dev core runs the module observing: it starts nothing and refuses every command.
