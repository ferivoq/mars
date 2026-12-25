# marshall

The extension behind the Bluetooth panel's page for Marshall speakers, headphones and earbuds.
Their sound plays over the classic link; their settings are GATT characteristics on the LE side
of the same device. It publishes the topic `marshall` (state): one entry per connected device,
keyed by the row id of `bluetooth.devices` (the BlueZ object path). Verbs:
`set {device, control, value}`, `retry {device}` and `set_up {device}`. There is no `ring`.
`share/MarshallPage.qml` is the only reader ("The page").

This file holds the protocol, what is proven and what is not, what is left out and the values
that are never sent. The link's life, the retries, how a set flows and what a brand supplies are
in `../shared/accessory/CONTEXT.md`; opening the LE side, the second bond and `set_up` are in
`../shared/accessory/src/gatt/CONTEXT.md`.

## Where the facts come from

The vendor publishes none of this. The sources, facts and numbers only, no code:

- **Measured**: an Emberton II, read and written by hand on 2026-12-22.
- **Measured on a MAJOR V**, 2026-12-25: its LE side and what it lists, nothing written.
- **Read**: how the vendor's Android app (3.9.2) behaves: which characteristic it reads and
  writes for each setting, and with which bytes.

| Fact | Status |
|---|---|
| Old family: service `aa00`, characteristics `aaXX` | Measured |
| Tone `aa33`: 0, 1, 2, read and write; it does not notify | Measured |
| Stack mode `aa2a`: 0 and 1, read and write; it notifies | Measured |
| Everything in `aa00` needs a bonded, encrypted LE link; `180a` and `180f` do not | Measured |
| The advert's layout under company `0x065A` | Measured |
| Reading a characteristic no control needs (`aa10`) dropped the link | Measured |
| The new family: the MAJOR V lists `0017` and `002f`, both read, write and notify | Measured |
| The MAJOR V's LE side has a fixed random address of its own and never merges with the classic device | Measured |
| Stack mode values 2 and 3 | Read |
| Noise, its levels, bass and treble, the equalizer in both schemes, the custom bands, placement, night mode, touch lock, battery preservation | Read |
| The earbuds' right, left and case battery levels | Read |
| Which of those notify | Read; never relied on (see "Reading") |

Nothing but tone and Stack mode was ever written to a device. A model that behaves differently
from the app's reading shows as a refused write (the call fails, the link stays) or as a value
that does not parse (the control is not shown).

## Transport

- `LINKED_BY` is `Characteristics { uuids: characteristic::USED, is_advert_of }`. `USED` is
  every UUID of the table below, both families. Nothing else is ever read, written or
  subscribed to.
- Two families carry the same settings with the same bytes. New:
  `0000XXXX-1337-1dea-feed-c0ffee70c0de` (service `fccd`). Old:
  `0000aaXX-0000-1000-8000-00805f9b34fb` (service `aa00`). Per characteristic the new one is
  used when the device has it, else the old one (`Readings::present`), so a device that mixes
  them works.
- The LE side of a classic device is found by its advert, never by name: manufacturer data
  under company `0x065A` (`0x5A06` is taken too, for a stack that reads the id the other way
  round), byte 0 the model, 1 the colour, bytes 2..7 the classic address in reading order,
  byte 8 = 1 in pairing mode. `advert::is_advert_of` compares bytes 2..7 and nothing else.
- No model list. What a device can do is what it has ("By presence").

## Characteristics

"new / old" are the `XXXX` and `aaXX` parts of the two families. Battery, firmware and model
are the standard ones. The earbud levels are `7a573e5d-9330-4d9b-8660-63c33fc5XXXX`.

| `Characteristic` | new / old | Read | Written |
|---|---|---|---|
| `Tone` | 0025 / aa33 | 1 byte: 1 Marshall, 2 Push, 0 Voice | the same byte |
| `Stack` | 001c / aa2a | 1 byte: 0 off, 1 on, 2 stop failed, 3 start failed | `[0]` or `[1]` |
| `Noise` | 0013 / aa20 | 1 byte: 0 off, 1 cancelling, 2 transparency | the same byte |
| `Cancelling` | 001a / aa28 | 1 byte, 0..100 | the same byte |
| `Transparency` | 0019 / aa27 | 1 byte, 0..100 | the same byte |
| `TwoBand` | 000f / aa16 | 5 or 8 bytes `[bass FF FF FF treble ...]`, each 0..10 | `[bass FF FF FF treble 0 0 0]` |
| `Equalizer` | 0017 / aa25 | two schemes, below | `[0 slot]` or `[1 slot preset]` |
| `CustomEq` | 0018 / aa26 | 5 or 8 bytes, the first five are the bands, each 0..10 | the five bands |
| `Placement` | 001e / aa2c | 1 byte, 0..5 | the same byte |
| `NightMode` | 001f / aa2d | 1 byte, 0 or 1 | `[0]` or `[1]` |
| `TouchLock` | 0014 / aa21 | 1 byte, 0 or 1 | `[0]` or `[1]` |
| `Preservation` | 002f / none | 3 bytes or more, byte 2 is the level 0..3 | 1 byte, the level |
| `Battery` | 2a19 | 1 byte, 0..100 | never |
| `RightBattery`, `LeftBattery`, `CaseBattery` | 0001, 0002, 0003 | 1 byte, 0..100 | never |
| `Firmware` | 2a26 | text | never |
| `Model` | 2a24 | text | never |

- `TwoBand` is the same characteristic as a five-band graphic equalizer on other models. Only
  the two-band form is read: bytes 1..3 all `FF`. Anything else is not shown.
- Placement's six values are edge or set back, each by a wall, in a corner or in the open
  (`placement.rs`). The names are ours.
- Tone 2 is "Push" here, as the plan says; the app's own word for it differs by version.
- The custom bands are named by their frequencies: 160 Hz, 400 Hz, 1 kHz, 2.5 kHz, 6.25 kHz.
- One battery or three (`Readings::present`): a device with any of the three earbud levels has
  no single battery, whether or not that level can be read, and its `2a19` is left alone. A
  `2a19` that repeats (`Found::repeated`) on a device with none of the three is one battery per
  part with nothing here to tell them apart, so no battery is shown.

### The equalizer's two schemes

A device has up to three equalizer slots; one is active; each slot holds a preset.

- **First scheme**, exactly 3 bytes: `[active 0..2] [slot 2's preset] [slot 3's preset]`.
  Slot 1 is always Flat and takes no preset. Presets are the genre list. Custom is always
  offered.
- **Second scheme**, first byte `FF`: `[FF] [slot count 1..3] [active] [list] [flags]` and then
  one preset per slot. `list` 0 is the genre list, 1 the boost list. Bit 0 of `flags` says the
  device has Custom. Every slot takes a preset.
- Genre list: 0 Flat, 1 Custom, 2 Rock, 3 Metal, 4 Pop, 5 Hip-hop, 6 Electronic, 7 Jazz.
  Boost list: 0 Flat, 1 Custom, 2 Bass boost, 3 Mid boost, 4 Treble boost, 5 Mid reduction.
  "Mid reduction" is the app's own label for 5, kept because nothing else says what 5 does;
  the other names are ours.
- Writes are the same in both: `[0 slot]` makes a slot active, `[1 slot preset]` gives a slot
  its preset. Only the active slot's preset is ever set.
- Any other first byte, an unknown `list`, a slot count outside 1..3, an active slot the count
  does not cover, or too few preset bytes: nothing of the equalizer is shown. A preset byte the
  list does not name shows the choice with nothing picked.

## By presence

A control is in the view only when all of this holds (`Readings::place`, `Readings::value` and
the codecs):

1. The device has the characteristic, in either family.
2. It is readable, and writable too unless it is battery, firmware or model.
3. Its value was heard, by a read or a notification.
4. The value parses.

For a one-byte choice (tone, noise, placement) "parses" means one byte long. A byte the table
does not name shows the choice with nothing picked, never a wrong pick, and a pick from the
list can still be set. A value of another length hides the control.

## Reading

- `to_ask` is `Readings::owed`: every usable characteristic not yet asked or marked to be read
  again, with three limits. Nothing at all is read when the device has no control. The two
  noise levels are read only when the device has the noise mode. The custom bands are read
  only while the active preset is Custom.
- Each read is answered alone, with its value or with `ReadFailed` (the base gives a read 2 s).
  `ask_no_more` is never called for reads on this transport and does nothing here.
- The link is judged once, when every owed read was answered (`Marshall::settle`, only while
  the link is `Trying`):
  - a control has a value that parses: `Link::Ready`. A control whose read failed is hidden.
  - no control parses and a control's read failed: `link_lost`, so the base closes the link,
    the retries follow and the last one ends as `failed` with Try Again. A slow first read
    never ends as a ready page with nothing on it.
  - no control parses and every one answered (only `000f` / `aa16`, holding five real bands):
    `Link::Unsupported`, as when the device has no control at all. The base lets the link go.
- A value that does not notify goes stale when the vendor's phone app changes it, and a custom
  band is written together with the four others as last heard. So values are read again
  (`again`), with the old ones staying on show until the answer comes:
  - after a write, when the device's characteristic has no notify flag. Whether something
    notifies is taken from the device's own flags, not from a table.
  - when the page is shown (`page_shown`): everything heard that does not notify, the custom
    bands and the battery too (not the firmware and model, which never change), and everything whose read failed, so a read that was slow at
    first gets another try.
  - the custom bands, whenever an equalizer value that is Custom arrives or is written.
  - after a write that got no answer in time (`unsure_of`), that characteristic, notify or not.
- After a write the written value is held as the value (for the equalizer and battery
  preservation it is patched into the longer value held).
- A read again that fails keeps the value held.

## Sets

`set {device, control, value}`, control words:

| Word | Value | Written to |
|---|---|---|
| `tone`, `noise`, `placement`, `battery_preservation` | a key of the choice | its characteristic, 1 byte |
| `anc_level`, `transparency_level` | 0..100 | `Cancelling`, `Transparency` |
| `bass`, `treble` | 0..10 | `TwoBand`, both levels |
| `eq` | a preset key the device offers | `Equalizer`, `[1 active preset]` |
| `eq_slot` | `"1"`, `"2"`, `"3"` up to the slot count | `Equalizer`, `[0 slot]` |
| `eq_band_1` .. `eq_band_5` | 0..10 | `CustomEq`, all five |
| `stack`, `night_mode`, `touch_lock` | `true` or `false` | its characteristic, `[0]` or `[1]` |

Refusals (`marshall/requests.rs`), in the order they are checked:

- The link is not `ready`: `NotReady`, or `UnsupportedModel` when it is `unsupported`.
- The device has no usable characteristic for the control: `NotOnThisModel`.
- A one-byte control whose value was not heard or does not parse: `NotReported`.
- A value of several bytes (`bass`, `treble`, `eq`, `eq_slot`, `eq_band_N`) is always built
  from the value heard last, and is `NotReady` without one. Nothing is ever written from a
  guess of the other bytes.
- A write the device refuses is the base's `denied`; the page says the device turned it down.
- `NotWhile`: a noise level outside its mode, `eq` while the first scheme's first slot is
  active, a band while the preset is not Custom.
- `BadValue` names what the control takes.

Stack mode 2 and 3 are not a state of the switch. They show as the entry's
`refused: {control: "stack", message}`, "Stack mode didn't stop" or "Stack mode didn't start",
which the shared page parts print under the switch. The switch itself shows on for 1 and 2
(a stop that failed is still on) and off for 0 and 3.

## Never sent

`forbidden::never_sent` is an allow list over the exact operation, checked by the base before
every send and once more inside `Request::operation`:

- A read goes only to a UUID in `USED`.
- A write goes only to a written characteristic of the table above, and only with a value the
  "Written" column allows: the right length and every byte in range. A preset byte must be in
  one of the two lists, a slot 0..2.
- So nothing reaches battery, firmware or model, and no empty value is ever sent.

Everything else on the device is out by construction. `NAMED` in `forbidden/tests.rs` names
what must stay out and the tests walk it: the firmware update service (GAIA `1100`..`1103`),
classic pairing mode `aa02`, rename `aa04`, connection control `0034`, auto power off, volume,
playback control, interaction sounds, the action button, source, eco charging, dynamic audio,
the timer, soundstage, the LED, the LE audio and input settings, USB, the earbuds' battery
status, the serial number `2a25` and the device name `2a00`.

## The view

One entry, `marshall/view.rs`. A key that is not shown is `null`.

| Key | Shape |
|---|---|
| `link` | the base's word |
| `battery`, `charging` | the shared shape: `single`, or `left`, `right` and `case` on earbuds; `charging` is always false |
| `tone`, `noise`, `placement`, `battery_preservation`, `eq`, `eq_slot` | `{chosen, options: [{key, name}]}`; `chosen` is `null` for a byte nobody names |
| `anc_level`, `transparency_level` | `{value, max: 100}`, each only while its mode is on |
| `bass`, `treble` | `{value, max: 10}` |
| `eq_bands` | `[{control, name, value, max: 10}]`, only while the preset is Custom |
| `switches` | `{stack, night_mode, touch_lock}`, each only when reported |
| `about` | `[{key, name, value}]`: `model`, `firmware` |
| `ringing` | always false |
| `refused` | only for a failed Stack mode |

`eq` is absent while the first scheme's first slot is active (it takes no preset); `eq_slot` is
absent on a device with one slot. There is no `noun`: the page parts take it from the product's
kind. The serial number is never read and never shown.

## The page

`share/`, built from the shared `Accessory*` parts only, in our own words.

- `MarshallPage.qml`: the state and the pages `main`, `tone`, `eq`, `placement`,
  `battery_preservation`. A sub page whose control goes away sends the person back to `main`.
  Set-up needs nothing here: `AccessoryState` asks for it by itself when the link is
  `needs_setup`.
- `MarshallMain.qml`: header; Sound (Sound mode and Equalizer as rows that open a page, Bass,
  Treble, Night mode); noise (`MarshallNoise.qml`: three discs and the level of the mode that
  is on); System (Stack mode, Touch lock, Placement, Battery preservation); About.
- `MarshallEqualizer.qml`: the slots, the presets, and the five Custom sliders.
- `MarshallWords.qml`: the switches' titles and notes.
- Sound mode is a list on its own page and not discs: there are no glyphs that say Marshall,
  Push and Voice.

## What is left out

| Left out | Why |
|---|---|
| Volume, playback, now playing | The Sound and Now Playing panels own them. Reading playback control dropped the link on the Emberton II |
| Rename, auto power off | The app has no page for them; never proven |
| LED brightness, timers, soundstage | Range or units unknown |
| Action button, source, connection control | Can cut the sound or drop someone's phone |
| Eco charging | Its long form sets charge limits and temperatures whose units are unknown; the short form alone would hide what the long one holds |
| Interaction sounds | Which bits a model has isn't said |
| The five-band form of `000f` / `aa16` | Only the two-band form is certain |
| Charging, of the device or of an earbud | The bytes of the earbuds' status characteristics (`...0101`..`0103`) are not known, and the cable status (`0026` / `aa37`) says a cable is in, not that it charges |
| The battery of a device with several `2a19` and no earbud levels | Which part each belongs to is in a descriptor the base does not read |
| The serial number | Never, by rule |

## Files

| File | Holds |
|---|---|
| `characteristic.rs` | The UUIDs, `USED`, and `Characteristic` with its new-then-old order |
| `readings.rs` | What the device has, what was heard, what is owed, when it is settled |
| `request.rs` | `Request` (`Read` or `Write` of a `Place`), and the check before it becomes an `Operation` |
| `forbidden.rs` | The allow list |
| `marshall.rs`, `marshall/requests.rs`, `marshall/view.rs` | The `Accessory`: control words, sets, the entry |
| `marshall/controls.rs` | The controls that parse: what the entry shows and what makes a link ready |
| `pick.rs` | One-byte values: a choice, a flag, a level |
| `tone.rs`, `noise.rs`, `placement.rs`, `preservation.rs`, `stack.rs`, `two_band.rs`, `custom_eq.rs`, `equalizer.rs`, `about.rs` | One value's bytes each |
| `advert.rs` | The advert match |

## Tests

No test touches Bluetooth. `marshall/tests.rs` has four made-up devices: a small speaker (old
family: tone and Stack mode), a home speaker (new family: bass and treble, placement, night
mode), headphones (noise with both levels, three equalizer slots, the custom bands, touch
lock, battery preservation) and earbuds (noise, the three battery levels beside a `2a19`).

| File under `marshall/tests/` | Covers |
|---|---|
| `link.rs` | Presence, the reads owed, when a link is ready, lost or unsupported |
| `again.rs` | What is read again: the page shown, Custom arriving, a write in doubt |
| `battery.rs` | One battery or three, a repeated `2a19` |
| `view.rs`, `odd_values.rs` | The entry, and values that do not parse |
| `sets.rs`, `equalizer_sets.rs` | The writes and the refusals |
| `end_to_end.rs`, `end_to_end/scripts.rs` | The base's watcher over its `FakeLe`: a set, a refused write, the page shown, the retries, a set-up through an advert |

`forbidden/tests.rs` holds `NAMED` and walks it and every written characteristic's edge values.
