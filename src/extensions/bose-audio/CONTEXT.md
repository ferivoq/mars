# bose-audio

The extension behind the Bluetooth panel's page for Bose headphones and earbuds. It talks BMAP,
Bose's control protocol, over the device's serial port service and publishes the topic `bose`
(state): one entry per connected device, keyed by the row id of `bluetooth.devices`. Verbs: `set
{device, control, value}` and `retry {device}`; there is no `ring`, as no source documents a find
feature. `share/BosePage.qml` is the only reader.

What every RFCOMM accessory extension shares (how the socket is opened, the link's retries, how
a set flows, what a brand supplies) is in `../shared/accessory/CONTEXT.md`. Bose publishes none of
this protocol; nobody here has a Bose device, so every byte sent is one a source below shows.

## Sources

Facts and numbers only were taken; no code was copied (BCN is GPL, GB is AGPL).

| Short | Project | Licence | What it proves |
|---|---|---|---|
| BC | github.com/aaronsb/bosectl | MIT | The widest function tables, one config per model whose docstring says what was checked on hardware (`python/pybmap/devices/*.py`), `NOTES.md`, `docs/architecture.md`, captured GET snapshots of a QC Ultra Headphones 2nd gen (`captures/`), and `conformance/cases/*.case`, each marked as capture, hardware report or synthetic |
| OH | github.com/ncr/omarchy-headphones | MIT | Its own raw captures of a QC45, a QC35 and a QuietComfort Headphones (`docs/captures/bose-*.txt`) and `PROTOCOL.md` lines 2285-2620. Independent of BC |
| BCN | github.com/Denton-L/based-connect | GPL-3.0 | Request and expected-reply bytes used on QC35 hardware (`based.c`, `based.h`) |
| GB | Gadgetbridge | AGPL-3.0 | A second source for many settings on QC35 and NC 700 (`service/devices/bose/BoseProtocol.java`, `BoseSupport.java`); its test vectors are hand-built |

A row is built when two independent sources agree, or one source shows it with bytes from
hardware. One source without a capture, or sources that disagree, leaves it out ("Skipped").

## Transport

- BMAP runs on the RFCOMM channel of the plain serial port record,
  `00001101-0000-1000-8000-00805f9b34fb` (GB connects by it; BC's QuietComfort Headphones and
  NC 700 notes; the channel number differs per model and unit, so it is never named). It is the
  one service `LINKED_BY` names.
- `00000000-deca-fade-deca-deafdecacaff` only marks a Bose device for mars-devices. Its channel
  repeats the beacon `ff 55 02 00 ee 10` and answers nothing (OH `bose-qc45-channels.txt`; BC
  NOTES, NC 700 section). It is never connected.
- The base opens that channel itself: 0x1101 gets no BlueZ profile, since every program that
  registers one shares it. The base asks the device over SDP and takes the channel of the first
  record whose class is 0x1101 (`../shared/accessory/CONTEXT.md`, "BlueZ"). A model that has
  several such records may answer BMAP on a later one, and the base has no channel probing (BC
  and OH probe 2, 8, 9). So: bytes that cannot be BMAP (a first byte above 31, which covers
  the beacon, or an operator above 7) turn the device `unsupported` until it reconnects, and a
  channel that stays silent ends as a link that does not answer ("Timers"): the base closes
  the socket and tries again, and after its retries the device is `failed`. Probing is a later
  feature of the base.
- One BMAP client at a time: the newest socket wins and the older one gets no more answers,
  with no error (OH `PROTOCOL.md:2611-2617`, one unit). Whether the Bose phone app is cut off by
  this program or the reverse is not known. What the user sees if the app holds the link: the
  page ends at "Couldn't reach the headphones" with Try Again, or controls that were shown stop
  following the headphones; and the app may lose its own controls while this page is open.
- No keep-alive and no polling: nothing is asked after the first round except a read-back.

## Frame

`block | function | flags | length | payload`, no marker and no checksum (BC `NOTES.md:142-148`,
GB `BoseProtocol.java:137-149`, OH `PROTOCOL.md:2300`, every frame in BCN). The low four bits of
`flags` are the operator; the device and port bits are sent as 0. `[B.F]` below is block B,
function F, in decimal.

| Operator | Name | Used |
|---|---|---|
| 0 | SET | never sent: needs the vendor's cloud sign-in on every block tested (BC NOTES:429-445) |
| 1 | GET | every read |
| 2 | SETGET | every write; the device answers STATUS with the value it now holds |
| 3 | STATUS | a value, as an answer or unasked |
| 4 | ERROR | payload[0] is the code |
| 5 | START | the mode switch and the mode table |
| 6, 7 | RESULT, PROCESSING | an action is done, or accepted and still running |

Reads split and join frames freely and are cut on the length byte (`frame.rs`). Frames nobody
asked for are stepped over (a QC35 sends `[5.1]` and `[4.2]` after the first answer, OH
`bose-qc35.txt`), and answers may repeat.

## What is asked on a new link

One question at a time, the next once the last was answered with STATUS or ERROR, or was given
up as unanswered (`asking.rs`, "Timers"). No source sends two requests back to back, so none
are here.

1. `[0.1]` GET `00 01 01 00`. Every source sends it first, and a QC35 answers nothing before it
   (OH, BC `qc35.py`). The text in its answer is not shown: its meaning is unsettled.
2. `[0.3]` GET: product id, u16 big-endian, then a variant (BCN `based.c:89-113`; BC capture
   `40 82 01`). A known id replaces the model taken from `product.id`.
3. NC 700 only: `[9.2]` SETGET `01 00 05 02 37`, as the Bose app sends it; without it the 700
   applies a write and answers nothing (BC NOTES:90-104; GB sends `[9.2]` too).
4. `[2.2]` battery. Its answer, STATUS or ERROR, makes the link `ready`; so does giving it up
   as unanswered, since the device has answered `[0.1]` by then.
5. `[0.5]` firmware, then one GET per function the model has (`model.rs`), and START `[31.1]`
   for the mode table on models whose modes can be switched.

## Timers

The base calls `woke` at the time `wake_at` names (`../shared/accessory/CONTEXT.md`); the clock is
`tokio::time::Instant`. Every answer in OH's `bose-qc45-session.txt` comes 10 to 30 ms after its
request, so each wait below is long against a device that answers at all.

- **The first question** `[0.1]` waits 3 s, is asked once more and waits 3 s again. Unanswered
  twice, the link ends as lost (`link_lost` from `woke`): the base closes the socket, its
  retries follow, and a channel silent through all of them is `failed`. What comes in between
  the end and the next try is not read.
- **Every later question** waits 2 s and is then passed over: the round goes on with the next,
  the function has no row, and an answer that still comes later is shown all the same.
- **The read-back of a mode switch** (`switching.rs`). After RESULT the GET goes at once. After
  PROCESSING it goes 500 ms later, since the switch is then still running (a QC45 and a
  QuietComfort Headphones answer only PROCESSING). No source measures how long the switch
  takes (OH `PROTOCOL.md` says its capture does not), so a read-back that still shows the old
  mode is made once more, 3 s later: the wait after which OH's capture read the new mode every
  time. When neither RESULT nor PROCESSING comes within 2 s, the mode is read back anyway. An
  ERROR to the switch cancels the read-back.

## Functions

| Function | Bytes | Sources |
|---|---|---|
| `[2.2]` battery | headphones: payload[0] percent (`64 ff ff 00`, or one byte on QC35). Earbuds: 4-byte parts `[level, ff, ff, part]`, part 1 right, 2 left, 3 case, 4 both; a level above 100 is unknown | OH QC45, QC35 captures; BCN; BC fixture `qc-ultra2-earbuds/battery-status.hex` |
| `[0.5]` firmware | ASCII | BC `qc-ultra2-firmware.case`, BCN `based.c:336`, GB |
| `[31.3]` current mode | GET answers `[index]`; START `[index, 0]` switches without the voice prompt and answers RESULT or only PROCESSING, so the mode is read back with a GET | OH `bose-qc45-session.txt`; BC per model |
| `[31.1]` mode table | START, empty; answers PROCESSING, a burst with one `[31.6]` STATUS per slot, then RESULT | OH `bose-qc45-session.txt` 9.08 s; BC QC45 doc |
| `[31.6]` slot | [0] index, [1-2] spoken prompt id, [3] editable, [4] configured, [6-37] name; only this head is read, the tail differs per model | OH, BC `parsers.py` |
| `[1.5]` noise cancelling | `[steps, step, flags]`; step 0 cancels most, so the level shown is `steps - 1 - step`; flags bit 0 on, bit 1 clear means it can be switched. SETGET `[step, on]` | BC NOTES 700 section and `nc700-set-anc-on.case`; GB |
| `[1.6]` QC35 noise value | `[value, mask]`, bit n of the mask set means value n is accepted. SETGET `[value]` | OH `bose-qc35.txt`, BCN `based.c:244-274`, BC, GB |
| `[1.7]` equalizer | 3 × `[least, most, current, band]`, signed; band 0 bass, 1 mid, 2 treble. SETGET `[value, band]` | BC `qc-ultra2-eq.case`, `nc700-set-eq-treble.case`, QuietComfort Headphones doc |
| `[1.10]` multipoint | bit 0 on, bit 1 supported, bit 2 can be turned off. SETGET `[0 or 1]` | BC (`qc-ultra2-multipoint-*.case`), GB |
| `[1.11]` self voice | `[persist, level, offered]`; level 0 off, 1 high, 2 medium, 3 low. SETGET `[1, level]` | BC `qc-ultra2-sidetone.case`, `nc700-set-sidetone-low.case` |
| `[1.4]` auto-off | minutes, one byte, or two little-endian. SETGET `[minutes]` | BCN `based.c:226-242`, GB; BC reads 180 on the 700 |
| `[1.9]` shortcut | `[button, press, action, supported mask, unavailable mask]`, masks big-endian, the first 1-4 bytes, the second 4 or absent. SETGET `[button, press, action]` | BC NOTES:355-369 (700, QC35), GB |
| `[1.3]` voice prompts | byte 0: bit 7 can be switched, bit 5 on, bits 0-4 language; bytes 1-4 the languages offered, big-endian. SETGET `[on << 5 | language]` | BCN `based.c:161-174`, BC, GB |

ERROR codes (BC `NOTES.md:666-680`, GB `BoseProtocol.java:126-135`): 1 wrong length, 3 no such
block, 4 no such function, 5 the operator needs the vendor's sign-in, 6 value not allowed, 8
refused by the firmware, 10 and 15 not in this state.

## Models

The model is the product id the device reports in `[0.3]` when that is a known one, else core's
`product.id` (`model.rs`). The device's name is never read: the owner types it.

| Model (product id; mars-devices id) | Changed here | Only shown |
|---|---|---|
| QC35, QC35 II (0x400C, 0x4020; `bose-quietcomfort-35-ii`) | noise value, self voice, auto-off, action button, voice prompts and their language | |
| NC 700 (0x4024; `bose-noise-cancelling-headphones-700`) | noise cancelling on/off and level, equalizer, self voice, shortcut | multipoint, auto-off |
| QC45 (0x4039; `bose-quietcomfort-45`) | mode, self voice | noise cancelling level, equalizer, multipoint |
| QuietComfort Headphones (0x4075; `bose-quietcomfort-headphones`) | mode, equalizer, self voice | noise cancelling level |
| QC Ultra Headphones 2nd gen (0x4082; no row yet) | mode, equalizer, multipoint, self voice | noise cancelling level |
| QC Ultra Earbuds 2nd gen (0x4062; `bose-quietcomfort-ultra-earbuds-2nd-gen`) | mode | equalizer, multipoint, self voice |
| QC Earbuds 2020 (0x402F; `bose-quietcomfort-earbuds-2020`) | mode | noise cancelling level, equalizer, multipoint, self voice |
| Ultra Open (0x4068; `bose-ultra-open-earbuds`) | mode | equalizer, multipoint |
| No hardware report: QC Ultra Headphones and Earbuds 1st gen (0x4066, 0x4072), QuietComfort Headphones 2nd gen (0x4083), QC Earbuds II (0x4064), QC Earbuds 2024, the Sport earbuds | nothing | mode, level, equalizer, multipoint, self voice, as far as each answers |
| Unknown | nothing | battery, firmware |
| SoundLink speakers (`bose-soundlink-*`) | `unsupported`, never connected: no source has their protocol | |

Battery and firmware are on every model. Why a write is only on some models: the equalizer on a
QC45 has two hardware reports that disagree on the byte order (BC QC45 doc); on the earbuds BC's
configs list the writes but show no capture; multipoint was switched on hardware only on the QC
Ultra 2nd gen (BC PR #47), and a 700 reports that it cannot be turned off.

Besides the model, the device's own bits decide: the noise cancelling switch needs flags bit 1
clear, the multipoint switch bits 1 and 2, the prompts switch bit 7; a noise value, a language
or a shortcut action is offered only when its mask has it, and an action also needs a name in
`choices.rs`. A band whose range is not centred on zero is left out, since the slider's middle
would be a guess. A function that answers ERROR, or nothing, has no row.

## Decisions

- **A set is shown once the device reports it.** The base answers `{ok}` when the frame is
  written (`../shared/accessory/CONTEXT.md`); the entry keeps the old value until the STATUS that
  answers the SETGET, and for a mode until the GET after RESULT or PROCESSING ("Timers" has
  when that GET goes). A read-back owed after a set needs no frame from the device to go out:
  the base asks `to_ask` after every write.
- **A device's ERROR to a set is said on the page.** It arrives after the call was answered, so
  it cannot fail the call. The entry holds `refused: {control, message}`, the base's shape,
  until the next set of that control or the end of the link, and the Kit's
  `AccessoryState.trouble` says it at that control. `message` is a sentence for codes 1, 3, 4,
  5, 6, 10 and 15 and null for any other, where the Kit says its own; the code goes to the log.
  An ERROR to a question is not a refusal: the function has no row.
- **Switching the 700's noise cancelling on is written until it holds.** The first write
  recalls the selected preset and ignores the step (BC `nc700-set-anc-on.case`); the same bytes
  are written again when the STATUS shows another step, three writes at most (GB writes three).
  The level has a row only while noise cancelling is on: the 700 takes a step only then, and a
  level set while it is off is refused as `NotWhile`.
- **The QC35's noise values have no strength in their names.** 0 is off; BCN, BC and GB call 1
  high and 3 low, and OH's blind listening test on firmware 1.0.4 heard 3 as the stronger. They
  are "Mode 1", "Mode 2" and "Mode 3" until someone with a QC35 settles it.
- **Mode keys**: `quiet` (0), `aware` (1), `mode_N` for the others. A slot is offered when it is
  0 or 1, or has a name or a known spoken prompt and is not editable or is configured (OH's
  rule). Without a table only Quiet and Aware are offered (index 0 and 1 on every model with
  the block: BC, OH).

## Skipped, and the never-send list

Skipped because one source shows them without a capture, or sources disagree: the QC Ultra
2nd gen live register `[31.10]` (level, spatial audio, wind block), auto pause `[1.24]`, auto
answer `[1.27]`, the 700's presets `[1.15]` and `[1.14]`, editing a mode slot `[31.6]`, media
keys `[5.3]`, volume `[5.5]`, the equalizer write on QC45 and the earbuds, the level write on
QC Earbuds 2020, auto-off and prompts writes outside the QC35, the charging state, find.

`allowed.rs` is an allowlist, the only thing between a request and a write: GET with no payload
on the thirteen functions read here, SETGET on the eight written here with their exact lengths,
`[9.2]` with its one payload, START `[31.1]` empty and `[31.3]` with two bytes. `Request` is a
closed set, `Request::frame` asks the list before building, and the base asks
`Headset::never_sent` again over the exact bytes, which also refuses what is not one whole frame
with plain flags. So everything else is refused, and the tests walk the frames known to do harm:

| Frame | What it would do |
|---|---|
| any SET | a write that needs the vendor's sign-in; may count as a failed sign-in |
| `[18.x]` | key exchange; `[18.24]` reads the identity resolving key that makes the device trackable |
| `[3.x]` | firmware update |
| `[4.1]`, `[4.2]`, `[4.3]`, `[4.7]`, `[4.8]`, `[4.10]`-`[4.12]` | connect, disconnect or remove a paired device, clear every pairing, open pairing, move the sound |
| `[4.4]`, `[4.5]`, `[4.9]`, `[0.6]`, `[0.7]`, `[0.12]`, `[0.17]` | read paired devices' addresses and names, the device's address and serial number |
| `[1.2]` SETGET | rename the device |
| `[7.4]`, `[31.9]` | power off; reset |
| `[31.6]`, `[31.8]`, `[31.4]` writes | overwrite the owner's saved modes, favourites, power-on mode |
| `[1.12]`, `[8.x]`, `[6.x]`, `[5.3]`, any other `[9.x]` | unknown or debug |

## Topic

```
link, noun ("headphones" | "earbuds" | "speaker")
battery: {single, left, right, case}     percent or null; single is headphones' one level
charging: {single, left, right, case}    always false: no source decodes charging
mode, anr, self_voice, auto_off, language: {chosen: KEY, options: [{key, name}]} | null
shortcut: the same with name ("Action button" | "Shortcut")
cnc_level, eq_bass, eq_mid, eq_treble: {value, max} | null
switches: {noise_cancelling, multipoint, voice_prompts}   only those that can be switched
status: [{key, name, value}]             what is only shown
about: [{key: "firmware", name, value}]
refused: {control, message} | null       message: a sentence or null
ringing: false
```

A control is null until its function was heard on this link. A value with no key is `other`,
named "Other", and a value held that is not offered is listed while it is held: both are the
base's `choices::view`, as `battery` and `charging` are its `Battery`.
`set` takes the control's key with a choice's key, a step from 0 to `max`, or true or false.

## The page

`BosePage` makes the `Extension`, the Kit's `AccessoryState` (topic `bose`, the noun from the
entry) and the subpages; `BoseMain` lays out the Kit's `AccessoryHeader`, then Noise, Sound,
General, Status and the Kit's `AccessoryAbout`, each drawn only when one of its rows is. The
mode or the QC35's noise value is the Kit's `AccessoryDiscs`, a subpage's list its
`AccessoryChoices`; `BoseWords` holds the switches' and the bands' words. Every
other refusal is said by the Kit part that asked.

## Tests

`captures.rs` holds the frames the sources captured; the one address in them (the QC35's
unasked `[4.2]`) is replaced by a made-up one.
Each is read as its source says (`frame/tests.rs`, `readings/tests.rs`), every request is
checked against the bytes the sources show (`request/tests.rs`), the never-send list is walked
(`allowed/tests.rs`), and `headset/tests` runs whole links from the captures: the order of the
questions, `ready`, each model's rows, sets held once reported, refusals. `tests/timing.rs`
runs every timer under a paused clock. There is no run over `FakeBluez`: nothing in this crate
touches the socket.
