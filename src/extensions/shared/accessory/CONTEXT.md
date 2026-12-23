# shared/accessory

`mars-ext-accessory`: the half of a Bluetooth accessory extension that no brand owns. An
accessory here is a device (earbuds, a speaker, a headset) whose vendor service is reached over
one of two transports: an RFCOMM socket (`Socket<Deframer>`: one BlueZ hands to a registered
profile, or, for the plain serial port service, one the crate opens itself) or GATT
characteristics over the device's LE side (`Gatt`, `src/gatt/CONTEXT.md`). The crate keeps one
link per connected device with its retries, reads the verbs `set`, `ring`, `retry` and `set_up`
from core, writes the frames and publishes the brand's topic. Rows, retries, verbs, the
never-send check and publishing are one copy for both transports (`watcher.rs`, `device.rs`,
`accessory.rs`); a transport only says how a link is opened, written to and heard. A brand supplies what only it knows by implementing `Accessory` for the state of one
device, and its `main` is `run::<Brand>()`. The crate also holds what every brand's view is
built from: `choices` (a pick from a list, shown as `{chosen, options}`) and `Battery` (the
`battery` and `charging` objects, with all four parts; a part with no level is never shown
charging, since the Kit draws no part without one).

The first brand is `../galaxy-buds`. A brand's `CONTEXT.md` holds its protocol and says what is
on its never-send list and why; this file holds what is the same for all of them.

## What a brand supplies

The brand's type is the state of one device. It also owns that device's `Link` value (a field),
and the base drives it through `link`, `set_link` and `forget_the_link`. The provided methods
(`wants_a_link`, `keep_arriving_socket`, `next_deadline`, `link_lost`, `disconnected`,
`begin_retry_if_due`, `retry`) hold the link's rules, so no brand repeats them. `wake_at` and
`woke` are the brand's own timer, and by default it has none.

| Item | Must return or do | Called |
|---|---|---|
| `Transport` | `Socket<D>` or `Gatt`. It fixes what `received` hears, what `framed` returns and `never_sent` sees, and the type of `LINKED_BY` ("Transports"). For a socket, `D` is the brand's `Deframer`: a `Default` iterator over messages with `received(bytes)`, keeping a partial message between reads; `received` hears its items, and a frame is bytes (`Vec<u8>` from `framed`, `&[u8]` to `never_sent`) | One deframer per socket followed |
| `Control`, `Request` | Closed sets: what a verb can ask to change, and what can be written. `Request` is `Copy` | |
| `LINKED_BY`, `TOPIC` | What the transport is told to use, and the state topic's name. A socket brand gives `Services::named(uuids, profile_path)`: the service UUIDs a device is linked through (lower case, at least one, checked when the constant is built; each is registered with BlueZ as a profile, except the serial port service 0x1101, which a brand names by the crate's `SERIAL_PORT_SERVICE`) and the base of the profiles' object paths (one per brand, so two brands never collide on the bus; profile N sits at `PROFILE_PATH/N`). A characteristics brand gives `Characteristics { uuids, is_advert_of }` | At start |
| `of_product(product)` | A device in `Link::Trying { retries_made: 0 }`. `product` is core's `product.id` for the row, empty when core has none | A row turns connected |
| `services_read(uuids)` | Tell the model from `Device1.UUIDs`. Set `Link::Unsupported` when this device cannot be driven | After each attempt's `UUIDs` read |
| `told(topic, value)` | Take in a core topic the manifest follows besides `bluetooth.devices` (the theme's colours). Provided, does nothing | Each time the topic comes, before `to_ask`; for a device that comes later, the last value of each, before its link opens |
| `link`, `set_link` | Read and write the brand's `Link`. `Link::NeedsSetup` is set only by the base (`needs_setup`), and left only by `begin_set_up` | By the base's provided methods |
| `forget_the_link` | Drop everything heard or asked on the link that ended: readings, held values, "already asked" marks. Not the model | Every time a link ends, before the new `Link` is set |
| `received(message)` | Take a message in. Set `Link::Ready` once enough has been heard for the entry to be worth showing, and not before | Each message heard on the current socket |
| `to_ask()` | The requests to send with no verb behind them (a greeting, a status question, a read-back after a set). Empty when nothing is owed. It must stop returning a request once `sent` was told of it | When a socket has just been followed, after the services are read on a followed socket, after every message heard, after every verb's write, and after `woke` |
| `followed(now)` | Note that a socket is now followed (start a quiet time the device needs before its first write). Provided, does nothing | Each socket followed, before `to_ask` |
| `wake_at()`, `woke(now)` | The time this device wants to be called back (a quiet time before the first write, a reply that never came, a read-back the device needs a moment for), or `None`. `woke` must move that time past `now` or clear it, or the loop wakes again at once. To give up on a device that never answered, `woke` calls `link_lost(now)` (the retries follow) or sets `Link::Failed`; the base then closes the socket instead of asking | `wake_at` before each wait; `woke` once that time has come, then `to_ask` |
| `ask_no_more()` | Give up what `to_ask` would return until the next link | A write of `to_ask`'s requests ran out of time (never a characteristic's read: that arrives as `ReadFailed`) |
| `page_shown()` | Mark what has to be read again because nothing notifies it. Provided, does nothing | One of the extension's surfaces became shown (`Event::Shown` going from none to some), on every device with an open link, before `to_ask` |
| `unsure_of(request)` | Note that this request may or may not have reached the accessory, so its value can be read back. Provided, does nothing | A write ran out of time. `to_ask` runs next, then the call is answered `timeout` |
| `control(word)` | The control a verb's `control` word names, else `None` | Each `set` |
| `set_request(control, value)` | The request, or a `Refused` saying why not | Each `set`, after `control` |
| `take_set(control, value)` | Provided: `set_request` written at once (`Taken::Write`). A brand that can have only one command out overrides it to keep the set and answer `Taken::Held`: the call is answered `{ok}` with nothing written, and the held set goes out from `to_ask` once the device is free (a newer set of the same control replaces it) | Each `set`, in place of `set_request` |
| `ring_request(on)` | The request, or a `Refused` | Each `ring` |
| `framed(request)` | The bytes to write, or `NeverSent` when the brand's own closed set refuses the request while building | Before each write |
| `never_sent(frame)` | True when these exact bytes are on the brand's never-send list, or are not a whole frame | Before each write, over the bytes `framed` gave |
| `sent(request)` | Hold what the request asked: the value of a set, the ring, the mark that a detail was asked | After the write succeeded, before the call is answered |
| `view()` | The topic entry of this device | After every event that may have changed it; the topic is published when the whole value changed |

Notes on the table:

- `Link::Trying` and `Link::Ready` mean a link is wanted; `Waiting` is between tries,
  `Disconnected` and `Failed` show as `failed`, `Unsupported` is final for the device, and
  `NeedsSetup` waits for the verb `set_up` ("Transports").
- `view()` carries `"link": link.word()`: `connecting` (trying or waiting), `ready`,
  `needs_setup`, `failed` (failed or disconnected), `unsupported`. The shared page parts (Mars.Kit `Accessory*`,
  `ui/qml/design/parts/accessory/CONTEXT.md`) also read `battery`, `charging`, `switches`,
  `about` and `ringing`, in the shapes `../galaxy-buds/src/buds/CONTEXT.md` gives; a brand that
  has none of a part leaves its key out or null. Any other key is the brand's own.
- `to_ask` is a list, not one request: the base writes each in turn, and a write that runs out
  of time stops the rest and calls `ask_no_more`. Galaxy Buds answer with nothing until their
  first status, so for them `to_ask` is empty until `ready`.
- `received` runs before `to_ask`, so a message that makes `to_ask` non-empty gets its answer
  in the same turn. A set whose `sent` marks a value to read back gets that read written right
  after the set itself.
- A socket can arrive before the attempt's `UUIDs` read has come back (the device opened the
  link itself). The read is then made again on the followed socket: `services_read` still
  runs, no `ConnectProfile` and no serial port follows, and `to_ask` is asked once the model is
  known. Until then `to_ask` runs with whatever `of_product` gave.
- A second socket for a device whose socket is still followed (BlueZ handed a new
  `NewConnection`) replaces it: `forget_the_link` runs, the link is `Trying` again, and the
  new socket is asked afresh.
- A device can turn a set down after the call was answered (the answer comes over the link
  later). The entry then carries `refused: {control, message}` (`message` optional, in plain
  words) until the brand drops it, normally at the next set of that control or when the link
  ends; the shared page parts show it under that control.

## How a set flows

`set {device, control, value}`, `ring {device, on}`, `retry {device}` and `set_up {device}` come
from core as calls; each is answered once with `{ok: true}` or a failure. `set_up` is answered
as soon as the set-up has begun (or is not needed); how it went is seen in the topic.

1. `set`: the `device` and `control` arguments must be text (`bad_request`). `A::control(word)`
   runs next, so an unknown control is `bad_request` ("no control WORD") before the device is
   looked up. An unknown device is `not_found`.
2. `set_request` or `ring_request` builds the request. A `Refused` becomes a failure:
   `NotReady` and `NotReported` are `unavailable`; `UnsupportedModel`, `NotOnThisModel`,
   `NotWhile` (a value the device takes only in another state, such as a strength while noise
   control is off) and `BadValue` are `bad_request`. `retry` has no request: `Accessory::retry` answers `Begun` (a
   new attempt starts), `NotNeeded` (nothing changes, still `{ok}`) or `UnsupportedModel`.
3. `framed(request)` builds the bytes. `NeverSent` here is `internal`.
4. `never_sent(&frame)` is asked over the exact bytes. True is `internal`, and nothing is
   written.
5. One write within the transport's limit (2 s for a socket, 5 s for a characteristic). Then `sent(request)`, then whatever `to_ask` now returns, then the
   reply `{ok: true}`.

A write that does not happen maps to a code core passes on (`NotSent` in `device.rs`):

| Cause | Code |
|---|---|
| a frame refused by the brand (`framed` or `never_sent`): a bug, no verb can ask for it | `internal` |
| no socket for this device right now | `unavailable` |
| the write broke the stream (a short write counts); the link ends and the retries begin | `failed` |
| the accessory turned the write down (an ATT error on a characteristic); the link is kept | `denied` |
| the socket took nothing for 2 s (nothing was sent), or a characteristic's write got no answer for 5 s (it may have arrived: `unsure_of`); the link is kept | `timeout` |

Core passes on only its own known codes (`KNOWN_CODES` in `mars-shell/core/daemon/src/modules/ext/session.rs`:
`bad_request`, `unknown`, `denied`, `unavailable`, `not_found`, `canceled`, `busy`, `timeout`,
`internal`, `failed`); any other arrives as `failed`. `unknown` is a verb that does not exist.
A failure's words are for logs and for a human reading a rig: the page says its own sentence
for the code. They name "the accessory", never a product.

A set is done when its frame is written, not when the accessory acknowledges it: some accessories
acknowledge nothing, and a wait would show a failure for a change they applied. What the brand
holds after `sent` is replaced by whatever the accessory reports next.

## The never-send rule

An accessory's protocol can have ids that do harm when sent: a factory reset, a firmware
update, a dump of the pairing keys. A brand lists them, and the list is checked in two places so
that no caller can get around it:

- The brand's own closed set, while building: `Request` is closed, only the brand's frame
  builder makes bytes, and it refuses an id on the list. `framed` returns that as `NeverSent`.
- The base's check of the bytes, before every write: `never_sent(&frame)` over what `framed`
  returned. It exists because the first check is only as good as every path that builds a
  frame; this one stops the write whatever built it.

Each brand says in its own `CONTEXT.md` what is on the list, why, and what its tests walk
through. The base has no list of its own.

## BlueZ

- BlueZ gives a socket for a custom service only to a registered `Profile1`: `RegisterProfile`
  with `Role = "client"`, then `Device1.ConnectProfile(uuid)`, and the connected socket arrives
  in `NewConnection`.
- Each of the services in `LINKED_BY` is its own registered profile, except the serial port service (below). A
  device is connected through the first of them its `Device1.UUIDs` lists (case ignored), else
  the first one named; a brand whose device must list one sets `Link::Unsupported` in
  `services_read`. Several services exist for brands whose models differ in it (a protocol
  generation, a per-model suffix). `AutoConnect` is false: core starts this program when an
  accessory connects, so BlueZ never has to.
- **The plain serial port service (0x1101) gets no profile.** Every program that registers a
  `Profile1` for 0x1101 shares that UUID, and BlueZ binds a device's service to whichever such
  profile it probed first. With two of these extensions running, or any other serial port
  program, `ConnectProfile` succeeded and `NewConnection` went to the other program, and the
  link sat at `connecting`. So a service equal to 0x1101 is never registered and never gets
  `ConnectProfile` or `DisconnectProfile`. This is decided per service: in a brand that has
  both kinds, a device linked through a vendor service still goes through its profile.
- A serial port attempt opens the socket itself, after the same `UUIDs` read
  (`Bluetooth::open_serial_port`, `serial_port.rs`):
  1. `Bearer.BREDR1.Connected` (the classic link, not any link) is read first. When it is false the attempt ends there
     (`SerialPortError::NotConnectedToUs`, "the accessory is not connected") and no socket is
     made: a `connect` to a device that is not connected makes the kernel page it, and so
     would bring back a speaker the user has just disconnected.
  2. The device's address is `Device1.Address`, and the adapter's is `Adapter1.Address` of the
     object `Device1.Adapter` names. Every one of these is a property read, never text taken
     out of an object path, and a read that fails ends the attempt with the bus's error. Both
     sockets are bound to the adapter, so on a machine with two adapters the other one never
     pages the device.
  3. The channel is looked up over SDP (`serial_port/sdp.rs`): an L2CAP socket to PSM 1, one
     `ServiceSearchAttributeRequest` for UUID 0x1101 asking the attributes 0x0001 and 0x0004,
     asked again with the continuation state while the answer carries one (4096 bytes of
     lists at most). The channel taken (`serial_port/records.rs`) is the RFCOMM one of the
     first record whose class list names 0x1101, the record Android's
     `createRfcommSocketToServiceRecord` picks. With no such record, it is that of the first
     record that has an RFCOMM channel.
  4. An RFCOMM stream socket is connected to that channel (`serial_port/socket.rs`): a
     non-blocking `connect`, awaited until the socket is writable, then `SO_ERROR`. Before the
     `connect` its security level is set to medium (`BT_SECURITY` at `SOL_BLUETOOTH`, level 2,
     any key size), so the link is authenticated and encrypted with the pairing's key. rustix
     has no call for that option, so this one `setsockopt` goes through `libc`. The SDP socket
     gets no level: service discovery needs none. The lookup and the connect together get the
     30 s a `ConnectProfile` gets.
  The socket comes back as `LinkEvent::Opened` and is followed exactly like one from
  `NewConnection`. A failure at any step is `NotOpened` with its reason, so the retries below
  cover it.
- Each of the two sockets is registered with the runtime once (`socket::connected` hands back
  the `AsyncFd` it awaited the `connect` on). The SDP one becomes a `Stream` as it is
  (`Stream::registered`). The RFCOMM one is taken back out as a plain fd, because everything
  after `LinkEvent::Opened` takes an fd, as from `NewConnection`.
- A serial port link ends when its socket is dropped; BlueZ is asked nothing, and sends no
  `RequestDisconnection` for it. When the user disconnects the device, the socket closes with
  the device's connection: a lost link, whose first retry (3 s) finds the row gone, or, with
  the row still there, finds `Connected` false and opens nothing.
- An attempt first reads `Device1.UUIDs` (kept since pairing) and hands them to
  `services_read`. Only an accessory that is still supported then gets `ConnectProfile` (or
  has its serial port opened), as a second task under the same attempt serial, so a device
  this extension cannot drive is never called. `ConnectProfile` answers
  `org.bluez.Error.InProgress` while the device's own connect is still running, the usual case
  right after the row turns connected; that is a failed attempt like any other, so the retries
  below cover it. `Device1.ServicesResolved` is not waited for: on at least one real device it
  stays false while the profile connects all the same.
- The reply to `ConnectProfile` comes after BlueZ has our answer to `NewConnection`. Once a
  socket has arrived nothing waits for that reply any more, and the tasks of the attempt are
  stopped.
- `Profile1` calls are taken only from the connection that owns `org.bluez`, whose unique name
  is read once at start.
- A socket arriving for a device whose link has failed or that is unsupported is closed:
  nothing asked for it. One arriving between tries is kept and followed, and counts as no
  retry: it is the link the next try would ask for, from a `ConnectProfile` BlueZ answered
  late or from the accessory's side.
- The socket is not a Unix socket, so tokio's `UnixStream` is wrong for it (its calls assume
  `AF_UNIX`). `rfcomm.rs` sets it non-blocking and registers the fd itself with `AsyncFd`
  (`Stream::new`).
- A frame goes out in one `write`. A short write would leave half a frame on the stream, so it
  counts as a broken stream. A write that runs out of time has therefore sent nothing (it was
  still waiting for room), and the link is kept: only a stream error ends it.
- What is asked of BlueZ (`UUIDs`, `ConnectProfile`, `DisconnectProfile`, `UnregisterProfile`)
  and opening the serial port are the `Bluetooth` trait, so tests run the loop over
  `FakeBluez`.

Everything in this section is the socket transport's; the characteristics transport's BlueZ
facts are in `src/gatt/CONTEXT.md`.

## Transports

- A brand names its transport by `Accessory::Transport`. `Transport` (`transport.rs`) holds the
  types behind it: `Named` (what `LINKED_BY` is), `Message`, `Frame`, `Handle` (what arrives
  when a link opens: a socket's fd, or the characteristics found), `Open` (what is written to)
  and `Source` (where messages come from), with `follow(handle)` splitting a handle into the
  last two and `next(source)` giving the next message, `None` when the link is over.
- `Frame` may be unsized, so a socket brand's `framed` still returns `Vec<u8>` and its
  `never_sent` still takes `&[u8]`: the trait says `<Frame as ToOwned>::Owned` and `&Frame`.
- `Stack<T>` is BlueZ as the loop needs it for transport `T`: `uuids`, `open`, `write`,
  `set_up`, `let_go`, `stop`. `Watcher<A, B>` runs over any `B: Boundary<A::Transport>`, and
  `Boundary::stack` turns the boundary type into its stack: each `B: Bluetooth` is its own
  stack (sockets keep no state between calls), and each `G: LeBluetooth` becomes
  `Owners<G>`, which keeps one owner per device (`src/gatt/CONTEXT.md`). So the rules above
  a boundary are the same code over the real BlueZ and over a fake. `Transport::Bluez` is the
  real one `run` uses.
- The time limit of a write is the transport's (`Stack::write` answers
  `Unwritten::TookNothing`): 2 s for a socket, 5 s for a characteristic.
- `open` answers `Ok(None)` when the handle arrives another way (a profile's socket comes in
  `NewConnection`), `Unopened::NeedsSetup` when nothing can be opened before `set_up`, and
  `Unopened::Failed` for the retries.
- `let_go` is called for every device when its row leaves (`Leaving::RowGone`), when a link
  that was open is closed because the brand stopped wanting it (`Leaving::NotWanted`), and
  when the program stops (`Leaving::Stopped { link_wanted }`). Sockets act only on a stop
  with a profile link wanted (`DisconnectProfile`); characteristics drop the LE link in all
  three, and only note the wish: the call returns at once.
- `Transport::LINK_ENDS_WHEN_UNWANTED`: after `received`, a characteristics brand that no
  longer wants its link (it set `Link::Unsupported` or `Failed`, or called `link_lost`) has
  the link closed and let go. A socket brand's socket stays as it always did: at least one
  brand learns that a model is unsupported from a message, and closing its socket there
  would be new behaviour on a device nobody tested it on.
- `Event::Shown` also makes `to_ask` run for socket brands, whose `page_shown` does nothing:
  `to_ask` returns only what is owed, so nothing new is written.
- `set_up` is awaited by a task of the watcher, not of the device's entry, so a row that
  leaves and comes back while it runs (pairing the LE side can drop the classic link once)
  does not lose its end. That end is applied to the entry that is waiting for it (no attempt
  running and a link wanted): success starts a fresh attempt, failure is `Link::Failed`, with
  no retries of its own. An entry made while the set-up runs (the row came back) has its own
  attempt, which the device's owner opens after the set-up, so it shows `connecting` and
  never `needs_setup`. One set-up runs per device; a second `set_up` meanwhile is answered
  `{ok}` and starts nothing. When the program stops, `stop` has the stack end what is running.
- `BluezEvent<H>` carries the transport's handle in `Opened`; `H` defaults to a socket's fd.
  The characteristics transport only ever sends `Left`.

A brand whose device is reached another way brings its own `Transport`: `../playstation` writes to
the kernel's input device and lives whole in that crate.

## Which rows

Core tells this program `bluetooth.devices` with only the rows whose `product.extension` is
its id (`own_devices::rows_of` in core's `ext` module), connected or not. So every row that is
`connected`, or `wired` (paired and on a USB cable), is a device to link, and nothing here looks at `product.extension` again. A row's
`product.id` goes to `of_product`.

## Events

The loop reads two channels besides core's:

- `BluezEvent` from the `Profile1` object and the name watch: `Opened` (a socket),
  `DisconnectAsked`, `Left` (BlueZ's profile is gone).
- `LinkEvent<T>` from an attempt's tasks: `ServicesRead`, `Opened` (the serial port's socket,
  or the characteristics found), `NeedsSetup`, `NotOpened` (with the reason), `Heard` (one
  message), `Closed` (the link ended), and `SetUp` (a set-up's end, by device).

Every `LinkEvent` but `SetUp` carries the attempt: the device and a serial. A new attempt (the first one,
a retry, a socket followed) takes a new serial, and a report whose serial is not the device's
current one is dropped. That is how a late `NotOpened` of an attempt the row has since replaced
changes nothing, and how a serial port opened for such an attempt is closed instead of
followed.

## Decisions

- **A link that fails or closes is tried again** while the row stays connected: after 3 s, then
  6 s, then 12 s, and `link` stays `connecting` meanwhile. When the third retry fails too it is
  `failed`, until `retry` starts a fresh run or the row leaves and comes back. A link that got
  `ready` has its three retries again. The first wait is longer than the 2 s BlueZ keeps a
  device connected after it has asked the profiles to disconnect (`DISCONNECT_TIMER`), so a
  device on its way out is gone from the rows before a retry could call it back.
- **A disconnect BlueZ asks for is not a lost link.** `RequestDisconnection` comes when the
  user disconnects the device, or when something has BlueZ drop this profile alone. The socket
  is dropped and no retry is timed: a `ConnectProfile` a few seconds later can page a device
  back that was just told to go. `link` shows `failed` until the row leaves, and the row
  coming back is a new device with a fresh run. Should the row stay connected, a socket that
  arrives is still kept and followed, and `retry` begins a fresh run: `connecting` there would
  say something is happening when nothing is. A serial port link has no profile, so none of
  this reaches it ("BlueZ").
- **A second `NewConnection`** for a device whose socket is open replaces the socket. The topic
  keeps its values until the device reports over the new one.
- **When BlueZ goes, the program ends with an error.** A bluetoothd that restarts has lost the
  profile, and its new connection has another unique name, so every `ConnectProfile` and every
  `Profile1` call would fail from then on. Waiting for core to close the connection is not
  enough: the device can be back within the 30 s core waits without a device, and then it
  never closes. So `run` ends on `Profile1.Release` and on any `NameOwnerChanged` of
  `org.bluez` (followed from before the owner is read, so a change in between is not missed),
  without unregistering or disconnecting anything: whoever would be asked is gone. The process
  exits with a failure; systemd starts it again (`Restart=on-failure` in `mars-ext@.service`)
  and core connects again as after any connection that ended with a device connected (core's
  `ext/CONTEXT.md`, `devices`: at once after a run of 30 s or more, else after 1 s, 5 s,
  30 s...). The new process registers the profile with the new owner. A brand with only the
  serial port service has no profile to lose and ends the same way: its devices went with
  bluetoothd, and their `UUIDs` are read from the new one.
- Core closes its connection when the last device disconnects, and the program then drops each
  profile link that is still wanted (`DisconnectProfile`), closes each serial port socket,
  unregisters the profiles and exits.
- **Nothing blocks the loop for long.** A write that gets no room costs the loop 2 s once; the
  brand's `ask_no_more` keeps the next message from costing another 2 s.

## Tests

- The base's own tests use `test_accessory.rs`, a made-up accessory (lines split at a newline,
  a vendor service first and the serial port service second, a UUID that marks it unsupported,
  a `level` message that makes it ready, a greeting from `to_ask`, one settable control, a
  request whose frame is on its never-send list and one that `framed` refuses). It stays
  `#[cfg(test)]`; a brand does not see it.
- A brand enables the `fake` feature in its dev-dependency
  (`mars-ext-accessory = { path = "../shared/accessory", features = ["fake"] }`) to get `FakeBluez`
  (notes each call's name, answers `with_uuids`), and runs
  `Watcher::over(core, FakeBluez, bluez_events)` with `mars_ext::connect` over a socket pair,
  handing sockets in as `BluezEvent::Opened`. A serial port brand hands its socket to
  `FakeBluez::serial_port_will_open` instead, before the row is told: the fake opens the
  serial port with the sockets it was handed, in order, and fails when none is left (with the
  error of an accessory that lists no serial port). Read replies and the topic from the core
  end of the pair with `mars_ext::wire::FromExtension`.
- A brand's state is tested directly through its `Accessory` methods: feed `received`, ask
  `view`, `set_request`, `to_ask`, `framed` and `never_sent`. The retry rules are tested in this
  crate; a brand only checks that its own `Link` changes (`Ready`, `Unsupported`) come when
  they should.
- Time-dependent tests use `#[tokio::test(start_paused = true)]` and `Instant` from `tokio::time`.
  Tests that read a real socket do not pause the clock: auto-advance would run a 2 s write
  timeout out before the peer has been scheduled.

## A new brand extension

Copy `../galaxy-buds`: a standalone crate with its own `[workspace]`, path dependencies on
`mars-ext` and `mars-ext-accessory`, the same lints, `clippy.toml` and `rustfmt.toml`, the same
`Makefile`, and a `share/manifest.toml` with `wake = "devices"`, `commands = ["set", "ring",
"retry"]`, a topic of kind `state` and `[uses] topics = ["bluetooth.devices"]`. `lib.rs` has
`pub fn run() -> ExitCode { mars_ext_accessory::run::<Brand>() }`, keeping the brand's types
private, and `main.rs` calls it. The brand's `Cargo.lock` is its own: the build uses `--locked`.
A characteristics brand adds `"set_up"` to `commands` (`src/gatt/CONTEXT.md`).
