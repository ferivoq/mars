# ext: the installed extensions

Words: Extension, Manifest, Trigger (src/mars-shell/GLOSSARY.md). Decisions: docs/adr/0004 (pacman
packages), 0005 (a unit core starts, on a socket core makes). The wire: INTERFACE 3.25i.

## Where an extension is

- Its manifest: `$MARS_PREFIX/share/mars/extensions/ID/manifest.toml`, the folder's name is its
  id. Read once when core starts: an extension installed later is seen at the next start. A
  manifest that doesn't read leaves only its own extension out (logged).
- Its program: `$MARS_PREFIX/lib/mars/extensions/ID/run`, started by `mars-ext@ID.service`.
- Its socket: `%t/mars-ext/ID.sock`, held by `mars-ext@ID.socket`. Connecting to it is the
  start (systemd starts the service on the first connection). When the socket isn't there,
  core starts the socket unit once and connects again.

## Waking

- Both kinds are connected once when core starts, so each can publish what it has.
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
- A pause before a retry ends early only for a command, never for a trigger.
- An extension decides by itself when it is idle and exits; core keeps the values it last
  published, so it publishes its empty state before it goes.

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

## Its bar item and panel

`[bar] item = "FILE.qml"`, `run = "start" | "end"` and `[panel] file = "FILE.qml"` name QML files
beside the manifest (a bare name, `[A-Za-z][A-Za-z0-9_-]*.qml`, so nothing outside its folder).
The `ext` topic lists every installed extension with those files' whole paths; the ui loads them.
Its `surface`, `ext.ID`, is its one name in the ui: its bar item's id in the bar's default order
(bar/CONTEXT.md, "Item runs"), its panel's name (PanelSlot gives the panel that `name`, whatever
the file says), so `toggle ext.ID` opens it and `ui.shown` tells the extension. No built-in id
has a dot, so none can clash. Settings > Bar draws an extension's item as its stand-in. The topic is published on dev cores
too: it starts nothing.

## Shown

The surfaces in `ui.shown` named `ext.ID` or `ext.ID.*` are told to it on connecting and on every
change (`{"tell": {"shown": [...]}}`), so it can read what only a shown panel needs.

A dev core runs the module observing: it starts nothing and refuses every command.
