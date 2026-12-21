# The link to the earbuds

How `watcher.rs` (the one loop), `device.rs`, `link.rs`, `bluez.rs` and `rfcomm.rs` get a
socket from BlueZ and keep it. The service, the frame and the messages are in the extension's
`CONTEXT.md`; what a pair's entry shows is in `../buds/CONTEXT.md`.

## BlueZ

- BlueZ gives a socket for a custom service only to a registered `Profile1`: `RegisterProfile`
  with `Role = "client"`, then `Device1.ConnectProfile(uuid)`, and the connected socket arrives
  in `NewConnection`. GBC and BT both connect this way. `AutoConnect` is false: core starts this
  program when earbuds connect, so BlueZ never has to.
- An attempt reads `UUIDs` (kept since pairing) for the model and calls `ConnectProfile` once.
  It answers `org.bluez.Error.InProgress` while the device's own connect is still running, the
  usual case right after the row turns connected; that is a failed attempt like any other, so
  the retries below cover it. `Device1.ServicesResolved` is not waited for: on Buds4 Pro it
  stays false while the device is connected and the profile connects all the same.
- The reply to `ConnectProfile` comes after BlueZ has our answer to `NewConnection`. Once a
  socket has arrived nothing waits for that reply any more.
- `Profile1` calls are taken only from the connection that owns `org.bluez`, whose unique name
  is read once at start.
- A socket arriving for earbuds whose link has failed or whose model is unsupported is closed:
  nothing asked for it. One arriving between tries is kept and followed, and counts as no retry:
  it is the link the next try would ask for, from a `ConnectProfile` BlueZ answered late or from
  the earbuds' side.
- The socket is not a Unix socket, so tokio's `UnixStream` is wrong for it (its calls assume
  `AF_UNIX`). `rfcomm.rs` sets it non-blocking and registers the fd itself with `AsyncFd`.
- A frame goes out in one `write`. A short write would leave half a frame on the stream, so it
  counts as a broken stream. A write that runs out of time has therefore sent nothing (it was
  still waiting for room), and the link is kept: only a stream error ends it.
- The four calls made to BlueZ are the `Bluetooth` trait (`bluez.rs`), so the watcher's tests
  run it over a fake that only notes them.

## Which rows

Core tells this program `bluetooth.devices` with only the rows whose `product.extension` is
its id (`own_devices::rows_of` in core's `ext` module), connected or not. So every connected
row is a pair to link, and nothing here looks at `product.extension` again.

## Decisions

- **A link that fails or closes is tried again** while the row stays connected: after 3 s, then
  6 s, then 12 s, and `link` stays `connecting` meanwhile. When the third retry fails too it is
  `failed`, until `retry` starts a fresh run or the row leaves and comes back. A link that got
  `ready` has its three retries again. The first wait is longer than the 2 s BlueZ keeps a
  device connected after it has asked the profiles to disconnect (`DISCONNECT_TIMER`), so a
  device on its way out is gone from the rows before a retry could call it back.
- **A disconnect BlueZ asks for is not a lost link.** `RequestDisconnection` comes when the
  user disconnects the earbuds, or when something has BlueZ drop this profile alone. The socket
  is dropped and no retry is timed: a `ConnectProfile` a few seconds later can page earbuds
  back that were just told to go. `link` shows `failed` until the row leaves, and the row
  coming back is a new pair with a fresh run. Should the row stay connected, a socket that
  arrives is still kept and followed, and `retry` (Try Again) begins a fresh run: `connecting`
  there would say something is happening when nothing is.
- **A second `NewConnection`** for earbuds whose socket is open replaces the socket. The topic
  keeps its values until the earbuds report over the new one.
- **When BlueZ goes, the program ends with an error.** A bluetoothd that restarts has lost the
  profile, and its new connection has another unique name, so every `ConnectProfile` and every
  `Profile1` call would fail from then on. Waiting for core to close the connection is not
  enough: the earbuds can be back within the 30 s core waits without a device, and then it never
  closes. So `run` ends on `Profile1.Release` and on any `NameOwnerChanged` of `org.bluez`
  (followed from before the owner is read, so a change in between is not missed), without
  unregistering or disconnecting anything: whoever would be asked is gone. The process exits
  with a failure; systemd starts it again (`Restart=on-failure` in `mars-ext@.service`) and
  core connects again as after any connection that ended with a device connected (core's
  `ext/CONTEXT.md`, `devices`: at once after a run of 30 s or more, else after 1 s, 5 s,
  30 s...). The new process registers the profile with the new owner.
- Core closes its connection when the last earbuds disconnect, and the program then drops each
  profile link, unregisters the profile and exits.
- A link attempt carries a serial, and each socket a new one. Its tasks report on another
  channel than core's topics, so a report of an attempt the row has since replaced or ended is
  told apart by the serial and dropped.
