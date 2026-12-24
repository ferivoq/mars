# shared/accessory, the characteristics transport

`Gatt`: an accessory whose controls are GATT characteristics on its LE side, while its sound
plays over the classic link (a dual-mode speaker or headphones). The crate's `CONTEXT.md` holds
what is the same for both transports; this file holds what only this one does.

## What a brand names, hears and writes

- `LINKED_BY` is `Characteristics { uuids, is_advert_of }`. `uuids` (lower case, 128-bit text)
  are the only characteristics ever read, written or subscribed to: a characteristic can end
  the link when it is merely read, so nothing a control does not need is touched. Listing what
  a device has is a `GetManagedObjects` on BlueZ, not traffic to the device.
- `is_advert_of(manufacturer data by company id, the classic address in reading order)` says
  whether an advert is this classic device's LE side. An unbonded LE side advertises under
  rotating random addresses, so it is found by what the vendor puts in the advert, never by
  name or address.
- `received` hears `Heard::Present` (which of its characteristics the device has, with `read`,
  `write`, `notify` and `repeated`; once, first on every link), `Heard::Value` (a read's answer
  or a notification alike; BlueZ can also signal a read's value, so the same value may come
  twice) and `Heard::ReadFailed`. `characteristic` is always the brand's own entry of `uuids`.
- A frame is an `Operation`: `Read(characteristic)` or `Write { characteristic, value }`.
  A write is `WriteValue` with `type = "request"` (with response), awaited by the loop.
- Reads never hold up the loop: `write(Read)` only queues, and one task per link
  (`reading.rs`) asks them one at a time, so a set, a row change or a stop never waits behind
  a round of reads. A read counts as sent once queued; its value or `ReadFailed` comes through
  `received`, so a read never leads to `ask_no_more`. A read with no answer in 5 s ends its
  round: what is queued behind it is `ReadFailed` too, unasked. The task ends with the link.
- Never sent, as `internal`, on top of the brand's `never_sent`: an empty value, a
  characteristic outside `uuids` or absent on this device, and one without the flag the
  operation needs. A write BlueZ answers with an error is `denied` and the link is kept; if
  the LE link went with it, the signal below ends it. A write with no answer in time is
  `timeout`, and the brand's `unsure_of` is told.
- A UUID can repeat across services of one device. The first by object path is used, its
  `Found` says `repeated`, and the other is logged and left alone.
- A `StartNotify` that fails does not fail the open: the characteristic is `notify: false` and
  the failure is logged. `InProgress` counts as subscribed.

## Where the LE side is

`le_side::bonded` answers it, afresh for every open and set-up:

- On the classic device's own object, when `Bearer.LE1.Bonded` is true there: BlueZ merged the
  two (measured: Marshall Emberton II).
- Else on an object of its own: one BlueZ holds an advert of that `is_advert_of` says is this
  device's, and that is LE-bonded. An accessory that keeps a second, fixed address for LE is
  never merged (measured: Marshall MAJOR V).
- Else nowhere, which is `NeedsSetup`. BlueZ does not keep adverts over its own restart, so an
  LE side of its own can be bonded and still not be known; a set-up's search hears it again and
  then neither connects nor pairs.

Below, `Bearer.LE1`, `ServicesResolved` and the characteristics are those of the object the LE
side is on; the classic link and the sound are always the classic device's.

## One owner per device

Nothing but a device's owner (`owner.rs`) connects, sets up or disconnects its LE side.
`Owners<G>` (`stack.rs`) is the stack: it keeps one owner task per device path and hands it
wishes (`Open`, `SetUp`, `LetGo`), which the owner runs one at a time, in the order they came.
So a new open waits for the disconnect before it, and a set-up is never crossed by an open.
The event loop only notes a wish; it never waits for BlueZ.

- While a wish runs, the owner keeps reading the wishes behind it. A `LetGo` cuts an open
  short. It cuts a set-up short only before `Pair` was asked (the person disconnected during
  the search); after that only a stop of the program does, and the `LetGo` waits its turn.
- An open nobody waits for any more (its entry closed) is cut short the same way, and an open
  whose answer nobody takes lets LE go.
- Whatever was cut short or failed is undone by the owner before the next wish: the search it
  started is stopped, the LE side's temporary object it asked to connect gets
  `Device1.Disconnect` (which also cancels a connect still pending), and LE is disconnected
  when it is up. When the LE side is the classic device's own object, it gets only
  `Bearer.LE1.Disconnect`: `Device1.Disconnect` would cut the sound. An open that found the
  device not connected or not bonded touched nothing and undoes nothing.
- BlueZ cannot cancel a pending `Bearer.LE1.Connect`: `Bearer.LE1.Disconnect` answers
  `NotConnected` while LE is down and the link still comes up later. So the owner remembers it
  (`le_pending`) and, with nothing else to do, watches for LE for 30 s and disconnects it when
  it comes. An open or a set-up asked meanwhile takes the link over. A failure is answered
  before that wait. A stopping program watches 0.7 s; LE that comes up after that stays up
  until the extension next runs.
- An open that fails after LE came up lets LE go, because `ServicesResolved` is cleared when
  either bearer drops and BlueZ may never set it again on the LE link that stayed: the retry
  starts from a fresh LE link.
- BlueZ allows one discovery per D-Bus client, so the owners share one turn (`one_search`):
  the set-ups of two devices run one after the other, and only the set-up that started a
  search stops it. A set-up's minute starts when it gets its turn.
- When the program stops, every owner is told at once and `stop` waits 1.5 s for all of them
  (core cuts the program off at 2 s). A stopping owner waits 400 ms for each answer: the
  request has reached BlueZ by then, and `Bearer.LE1.Disconnect` answers only after up to 2 s.

## Opening

Every attempt, after `services_read` left the device supported (`opening.rs`):

1. `Bearer.BREDR1.Connected` must be true; else the attempt fails, as for a serial port.
2. No bonded LE side ("Where the LE side is") is `Link::NeedsSetup`. Everything in the
   vendor service needs a bonded, encrypted LE link, and the LE side has its own bond, apart
   from the classic one. Nothing more is asked of BlueZ until `set_up`.
3. The device's signals are followed from here on (below).
4. On a merged object `Device1.PreferredBearer` is set to `bredr` when it isn't. Once LE-bonded, BlueZ connects LE
   by itself whenever the accessory advertises (back within 0.5 s of a disconnect, and
   `Device1.Connected` true with no sound link); with `bredr` preferred it stays down until
   asked. A failure to set it is logged and the attempt goes on: the controls work without it.
5. With LE down, the sound goes first: LE is not asked for until a `MediaTransport1` is under
   the device, 6 s at most. When an accessory connects by itself, BlueZ (5.88 `policy.c`) gives
   its sound 2 s and then connects it once; that one try fails as busy while the services of a
   LE link just made are being discovered, and the device stays connected without sound. A
   device that got no sound link in that time is connected over LE all the same.
6. While `Bearer.LE1.Connected` is false, `Bearer.LE1.Connect` is asked, and asked again every
   5 s. `InProgress` and `AlreadyConnected` (`BluezError::Underway`) only mean "wait": BlueZ
   answers `InProgress` also while a classic `Device1.Connect` is pending, and then starts no
   LE connection at all. Nothing is followed unless `Connected` is true.
7. The characteristics are there when `Connected` and `Device1.ServicesResolved` are true, at
   least one named characteristic is listed, and no characteristic was added and no flag
   changed for 500 ms. `ServicesResolved` alone is not enough: it is one flag for the whole
   device, classic service discovery sets it too, and `Bearer.LE1.Connect` answers before the
   characteristics are exported, which can come in parts.
8. All of 6 and 7 has 30 s. At the end, with LE up for 10 s or more and the services resolved,
   whatever named characteristics are listed are taken, also none: that is how a model without
   them is told, and it is the only way `Present` comes empty. LE that came up later than that
   proves nothing (classic discovery sets `ServicesResolved` too), so the attempt fails and is
   retried.
9. `StartNotify` goes to each characteristic that notifies or indicates, and the handle is
   followed: `Present` is the link's first message.

Losing the LE link (`Bearer.LE1.Connected` false) ends the link, and the usual retries follow.
Losing the classic link makes core's row go, which drops the device.

## Setting up

`set_up {device}` (`set_up.rs`), for a link that is `NeedsSetup`. A device that is LE-bonded
by now is done at once. Else, within one minute:

1. A discovery on the device's adapter, LE only, 15 s at most, until an advert matches
   `is_advert_of` for `Device1.Address`. `StopDiscovery` follows on every way out of the
   search (found, not found, a failed start, cut short).
2. `Device1.Connect` on the object found; a failure is tried once more on the same object.
   The LE side changes its random address every few minutes and BlueZ keeps the old object
   for a while: an object that could not be connected twice is disconnected, passed over, and
   the search runs again.
3. `Device1.Pair` (no question is asked: Just Works). Pairing with the LE link down fails,
   because BlueZ then tries the classic side.
   An object that is LE-bonded already is neither connected nor paired: BlueZ answers
   `AlreadyExists`.
4. BlueZ merges the LE side into the classic device's object (same path, both bearers bonded) or
   leaves it on its own; `Bearer.LE1.Bonded` on either is waited for, 20 s at most.
5. `PreferredBearer` to `bredr` on a merged object, and when the classic link was up before `Pair` and is down
   now (pairing can drop it once), `Bearer.BREDR1.Connect` once. A classic link that was
   already down is left down: the person disconnected. This step is outside the minute and
   cannot fail the set-up: the bond is there by now.

Then the link is opened as bonded. Any failure is `Link::Failed`, so Try Again (`retry`) leads
back through `needs_setup`. A row that drops while pairing and comes back has its open queued
behind the set-up ("One owner per device").

Known and left: a bonded accessory that lost its own key (it was reset) fails `ConnectLe` with
an authentication or missing-key error, and the link ends `failed` after the retries. Nothing
removes the stale bond; the person removes the device and pairs it again.

## Leaving

When a row leaves, when a brand stops wanting an open link, and when the program stops, the
owner disconnects LE (`Bearer.LE1.Disconnect`) once what it was doing has settled, so the
accessory's one LE link is free for a phone.

## BlueZ

- `LeBluetooth` (`le_bluetooth.rs`) is the boundary: property reads as `flag`, method calls as
  `call`, the device's signals as a stream of `Change`, and a discovery as a stream of
  `Advert`. `LeBluez` is the real one (bluetoothd 5.88: `org.bluez.Bearer.LE1` and
  `Bearer.BREDR1`, `Device1.PreferredBearer`), `FakeLe` the fake. The owner watch, a property
  read and `UUIDs` are the same code as the socket transport's (`bluez/shared.rs`).
- Signals are followed with these match rules: `PropertiesChanged` under the device's path
  (the device and its characteristics; a notification is a `Value` change of a
  `GattCharacteristic1`), and BlueZ's `InterfacesAdded`, kept only for the device's own path
  (the LE bearer can be added to the classic object already bonded, with no property change)
  and for characteristics and sound links under it (`Change::Listed`, `Change::SoundUp`). The second rule is not narrowed by
  argument: a D-Bus path argument matches children only with a trailing slash, which zbus
  does not take as an object path. Nothing polls.
- A flag reads as false only when BlueZ says the object, interface or property is not there
  (`UnknownObject`, `UnknownInterface`, `UnknownProperty`, `InvalidArgs`); no reply is an error.
- The adapter of a discovery is noted before `StartDiscovery` is asked, so a start whose
  answer never came is still stopped.
- When `org.bluez` changes hands the program ends with an error, as for sockets.
- Over LE the accessory's name can read with a trailing " [LE]", and BlueZ then shows that as
  the device's name. Core's naming drops it; nothing here reads names.

## Tests

`FakeLe` (feature `fake`, `fake_le.rs` with its state and its `LeBluetooth` side in `fake_le/`)
plays one classic device and what a discovery finds: `FakeLe::bonded()` or `unbonded()`,
`with_characteristic(uuid, flag words, value)`, `refusing_writes_to`, `failing_reads_of`,
`fall_silent_on` (reads and writes get no answer), `notify`, `lose_le`, `advertise`, and
`asked()` / `written()` for what reached BlueZ. For the rules above it can also: hold LE down
while a connect is underway (`holding_le_down`, `release_le`), be resolved by classic with
nothing exported yet (`resolved_by_classic`, `withholding_characteristics`, `export(device,
count)`), take its time to disconnect (`disconnecting_le_in`), fail a `StartNotify`
(`failing_notify_of`), fail the first connect of an advertised object (`flaky_at`), bond late
(`bonding_late`, `bond`), lose the classic link (`lose_classic`) and keep its LE side on an
object of its own (`with_le_side_apart_at`). It has a sound link unless
`without_sound`, until `start_sound`. `asked()` also notes
`Disconnect <path>`.

A brand runs `Watcher::<Brand, FakeLe>::over(core, fake, bluez_events)` as a socket brand does
over `FakeBluez`. The rules of this file are tested in `tests/` here over a made-up speaker
(`tests/speaker.rs`); a brand tests its own state. Not tested: the one-minute limit of a
set-up, which the fake has no way to stretch to.
