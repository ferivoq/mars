# galaxy-buds

The extension behind the Bluetooth panel's page for Samsung Galaxy Buds. It talks to the earbuds
over their vendor RFCOMM service and publishes the topic `buds` (state): one entry per connected
earbuds, keyed by the row id of `bluetooth.devices` (the BlueZ object path). Verbs: `set
{device, control, value}`, `ring {device, on}` and `retry {device}`. `share/BudsPage.qml` is the
only reader ("The page", below).

This file holds the protocol: where the facts come from, the service, the frame, the messages
and the ids that are never sent. The rest is beside the code it is about:

- `src/settings/CONTEXT.md`: the bytes of the settings dump (0x61) and of an acknowledgement
  (0x42).
- `src/model/CONTEXT.md`: what each model is offered and why, and how a model is told.
- `src/buds/CONTEXT.md`: the topic entry, when a verb is done, the verbs' failure codes.
- `../shared/accessory/CONTEXT.md`: what every RFCOMM accessory extension shares and this one
  builds on: the BlueZ profile, the link's retries, what ends the program, how a set flows,
  what the brand supplies.

Samsung publishes none of this protocol. Everything below was worked out by other projects or
read from Samsung's own Android client; this file says which fact comes from where and how far
to trust it.

## Sources

Facts and numbers only were taken. No code was copied: GBC, BT, GB and BL are GPL or AGPL, and
SA is proprietary.

| Short | Project | Licence | What it proves |
|---|---|---|---|
| GBC | github.com/timschneeb/GalaxyBudsClient | GPL-3.0 | The widest id and offset tables, one spec per model. Buds4 Pro support was tested on hardware by its author; Buds3 Pro started as "untested", and it calls its own Buds Core and Buds3 FE layouts "not properly implemented". |
| BT | github.com/JadedJak/budstrack | GPL-3.0 | A working Linux client on Buds3 Pro: framing, CRC, the service UUID, battery in 0x60 and 0x61. |
| NB | github.com/RiklloD/NebulaBuds | MIT | A client built on a Buds4 Pro (SM-R640): its README section "Protocol notes (Buds4 Pro)" lists what was verified on the device. |
| GB | codeberg.org/Freeyourgadget/Gadgetbridge | AGPL-3.0 | Sends settings to Buds Pro, Buds2, Buds2 Pro and Buds3 Pro, with one settings list per model; reads little back. |
| BL | github.com/maniacx/BudsLink | GPL-3.0 | Takes GBC's names and values, so it is a second source only where its code differs from GBC's. |
| MAN | Samsung's user guides for SM-R530/R630 (Buds3, Buds3 Pro) and SM-R540/R640 (Buds4, Buds4 Pro) | | Which features a model has, by name. No bytes. |
| SA | Samsung's Android plugin for the Buds4 family (`com.samsung.accessory.budsunitemgr` 9.0.10), read decompiled | proprietary | What the vendor's own client sends and reads on Buds4 and Buds4 Pro: the feature set of each, the whole 0x61 layout, each set's payload, how 0x42 is read. It has no older model in it. |

Where to look in them: GBC `GalaxyBudsClient/Message/SppMessage.cs` (frame),
`Message/SppMessageEnums.cs` (ids), `Message/Decoder/ExtendedStatusUpdateDecoder.cs`,
`Message/Decoder/StatusUpdateDecoder.cs`, `Message/Decoder/AcknowledgementDecoder.cs`,
`Message/Decoder/NoiseControlUpdateDecoder.cs`, `Model/Constants.cs` (UUIDs, model ids),
`Model/Specifications/*DeviceSpec.cs` and `Touch/*TouchMap.cs` (features and hold codes per
model), and beside that folder `GalaxyBudsClient.Platform.Linux/BluetoothService.cs` (the BlueZ
path); BT `budstrack.py`; GB `service/devices/galaxy_buds/GalaxyBudsProtocol.java`,
`res/xml/devicesettings_galaxy_buds_*.xml` and `res/values/arrays.xml` (what each model is
offered); SA (jadx names of that version) `i` and `jf2` hold each model's feature set, `q.C0`
builds every set, `er4` and `k` read 0x61, `er4` 0x22 and 0x29, `xr4` 0x68, `r9.B` 0x42, `t48.f`
holds the touch-and-hold codes.

Confidence below: high = two independent sources or a working client on that exact model;
medium = one working client, or one source and a matching captured frame; low = a guess, or the
sources disagree. A control is offered on a model only at high, or at medium where the one
source is SA, the vendor's own client. One third-party source alone, a guess or a disagreement
leaves it off that model (`src/model/CONTEXT.md` says which).

## Captured frames

`src/captures.rs` holds four real 0x61 frames, byte for byte from GBC
`GalaxyBudsClient.Tests/TestData/ExtendedStatusUpdate/` (`Buds4Pro_rev4.bin`, `Buds2Pro_rev13.bin`,
`Buds2_rev10.bin`, `BudsFe_rev2.bin`): data recorded from devices, not code. All four pass the
CRC here, and each is read in the tests with its own family's layout. The Buds4 Pro one is
revision 4 with a 62-byte payload, which holds every byte read here; Buds2 is revision 10 with
37 bytes, Buds2 Pro revision 13 and Buds FE revision 2 with 46. No capture of 0x60, 0x77, 0x42,
0xA1 or the answers to 0x22, 0x29 and 0x68 is published, and none of a Buds3 Pro or a Buds4; the
tests for those build payloads from the documented layout.

## Transport

- The service is RFCOMM under UUID `2e73a4ad-332d-41fc-90e2-16bef06523f2`; the channel number
  differs per device, so it is never named. Buds2, Buds Core, Buds2 Pro, Buds FE, Buds3,
  Buds3 Pro, Buds3 FE, Buds4 and Buds4 Pro have it (GBC device specs; GB reaches Buds2 and
  Buds2 Pro over the Serial Port UUID instead). Buds+, Buds Live and Buds Pro are served on the
  Serial Port UUID (`00001101`) alone, with the same frame, and the first Buds on another UUID
  and frame. None of those is handled: the one profile registered is for this service.
- The model id is not asked over this service: BlueZ holds it in `Device1.UUIDs`
  (`src/model/CONTEXT.md`).
- How BlueZ hands over the socket, and how it is read and written:
  `../shared/accessory/CONTEXT.md`.

## Frame

`FD | header u16 LE | id | payload | CRC u16 LE | DD`. Header bits 0-9: the length of id +
payload + CRC. Bit 13: a fragment. CRC-16/XMODEM (polynomial 0x1021, start 0) over id + payload.
High: GBC, BT, NB agree and the four captures check out.

- Bit 12 is not a reliable "sent by the earbuds" mark: the Buds2 Pro capture has it clear. It is
  not read.
- Fragments carry firmware and log transfers only, and no client reassembles them. A
  fragmented message is dropped whole: every frame with the bit set, and the first frame
  without it after them, which is the message's last piece and holds only its tail. Read as a
  message of its own it would be a short payload under a real id.
- Reads split and join frames freely. After a bad CRC or end byte only the start byte is
  dropped, so a real frame that begins inside the bad one is still found.
- A start byte whose frame is not all there yet does not hold back a whole, valid frame that
  begins at a later start byte: a stray 0xFD inside a broken frame can announce up to 1023
  bytes that never come. The later frame is taken and everything before it dropped. At most one
  longest frame (1027 bytes) stays unread between reads.

## Messages

| Id | Direction | Payload | Used for | Confidence |
|---|---|---|---|---|
| 0x60 | earbuds | `[rev, left %, right %, coupled, main, placement, case %, charging]` | battery, charging | battery high (GBC with GB, BL or BT per model; SA on the Buds4 family); charging per model, below |
| 0x61 | earbuds | settings dump (`src/settings/CONTEXT.md`) | battery and every setting's first value | per byte and family, there |
| 0x77 | earbuds | `[mode]` | noise mode changed on the earbuds or the phone | high on 4 Pro (GBC, SA, and seen in the frames logged); medium elsewhere (GBC only) |
| 0x42 | earbuds | `[id of a set, the value held...]` | the value the earbuds hold after a set (`src/settings/CONTEXT.md`) | medium (SA, on the Buds4 family); not for 0x78 (measured) |
| 0x78 | host | `[mode]`: 0 off, 1 noise cancelling, 2 ambient, 3 adaptive | set noise mode | high: 0-2 on every model here (GBC, GB, SA); 3 on Buds3 Pro (GB, BL, MAN) and the Buds4 family (SA, MAN) |
| 0x79 | host | `[left mask, right mask]`: bit 0 ambient, 1 adaptive, 2 off, 3 noise cancelling | the modes a side's touch and hold switches between | medium (SA), Buds4 family |
| 0x83 | host | `[level]` 0-4 | set noise cancelling level | high on 4 Pro (SA, NB, GBC) and 3 Pro (GB, BL) |
| 0x84 | host | `[level]` | set ambient level | high: 0-4 on 4 Pro (SA, NB, GBC), 0-2 on Buds2 (GBC, GB) |
| 0x86 | host | `[preset]`: 0 normal, 1 bass boost, 2 soft, 3 dynamic, 4 clear, 5 treble boost | set equaliser | high for 0-5 (GBC, GB, SA) |
| 0x8F | host | `[balance]` 0-32: 0 all left, 16 centre, 32 all right | set left/right balance | high (GBC, GB; SA on the Buds4 family) |
| 0x90 | host | `[touch controls, pinch, double pinch, triple pinch, pinch and hold, answer or end call, decline call, swipe, 1, 1]`, each 0 or 1 | set the pinch and swipe gestures | medium (SA), Buds4 family |
| 0x92 | host | `[left, right]`, and on the Buds4 family `[left, right, left assistant, right assistant]` | set touch and hold; the codes are per model, below | high |
| 0x7A, 0x6F | host | `[0 or 1]` | voice detect, noise controls with one earbud | high (GBC, GB; SA on the Buds4 family) |
| 0xDE, 0xDA, 0x6C | host | `[0 or 1]` | siren detect, adjust sound to fit, pause and resume media | medium (SA), Buds4 family |
| 0x6E | host | `[0 on, 1 off]` | in-ear detection for calls | medium (SA; NB and GBC agree), Buds4 family |
| 0x22, 0x29, 0x68 | both | asked empty; answered with text for the left bud then the right: 14 + 14 bytes, 11 + 11 bytes, and `[hw left, hw right, 20 bytes left, 20 right, ...]` | model number, serial numbers, software versions | medium (SA), Buds4 family |
| 0xA0 | host | empty | start ringing | high |
| 0xA1 | both | empty | stop ringing; the earbuds send it when a touch stopped the ring | high |

- Placement is two nibbles, left high: 0 means that bud is not connected, and its battery byte
  is stale. A case value of 0 or above 100 means the case is not reporting.
- Charging is bit 4 left, bit 2 right, bit 0 case, read from 0x60 only, on Buds3 Pro (BT, GBC)
  and the Buds4 family (SA). GBC alone has the byte on Buds FE, and on Buds2 and Buds2 Pro from
  some revision on, so there `charging` stays false. In 0x61 SA reads it at 43 on the Buds4
  family, where NB and BL say 42 and the capture cannot settle it. A 0x60 that ends before the
  charging byte still gives the battery, with nobody charging.
- The equaliser's custom preset is 6 in NB and SA and 7 in GBC. It is not offered; either value
  read from the earbuds is shown as `other`.
- Touch-and-hold codes differ per model, so they sit in the model's `Features` (`HoldCode`), not
  beside the choice's name. Buds2 and Buds2 Pro: 1 voice assistant, 2 noise controls, 3 volume,
  4 Spotify (GBC, GB). Buds3 Pro: 1 and 2 (GB, MAN). The Buds4 family: 1 and 2 are offered; SA
  also has 0 (off), 3 (a digital assistant, not volume), 5 (an app the phone runs) and 6
  (volume, on other models only). A code the model does not offer is shown as `other` and cannot
  be set. The two assistant bytes say which assistant a side's code 3 means (1 Google, 2
  another); they are sent as 0.
- The text in the three answers ends at the first zero byte. A side whose text is empty or is
  not printable ASCII has no value.
- SA rings the Buds4 family with 0xA6, and GBC uses it while the earbuds are worn from Buds2
  revision 9, Buds2 Pro revision 4 and Buds FE on; 0xA0 is what is sent here, to every model.

## The forbidden ids

Nothing here may send any of these:

| Id | What it does |
|---|---|
| 0xD4 | lists the link keys of every device the earbuds are paired with, in clear (NB). With those keys another machine can pass as the earbuds to the owner's phone |
| 0x50, 0x52, 0x53 | factory reset, after which the earbuds unpair (GB, SA); reboot; power off (GBC) |
| 0x56 | radio test mode (GBC) |
| 0xB0-0xBE | firmware update (SA) |
| 0x20-0x3D | debug modes and data, core dumps and trace logs (GBC, SA); 0x20 is multipoint on the Buds4 family (SA). The two exceptions are 0x22 and 0x29, sent empty to ask the model and serial numbers as SA asks them, on the Buds4 family only |
| 0x0F, 0xEA, 0x4C | a voice-command language model download, the self-diagnostics test mode, usage statistics (SA) |
| 0xAC, 0xAF | writes the offline-finding configuration, Samsung's switching between its own devices (SA) |
| 0xCC, 0xC3, 0xC7 | writes a hearing profile, head-sensor streaming, head-sensor calibration (SA) |

`frame::encoded` is the only place that builds an outgoing frame, `Request::frame` is its only
caller outside tests, and `Request` is a closed set: `Set` of a `Setting` (a fixed id per
variant, and per `Flag` for the one-byte switches), `Ask` of a `Detail`, and the two rings. The
list is `forbidden.rs`, and `Request::frame` asks it before a frame is built: an id on it is
refused (`NeverSent`, which fails the call as `internal`), and the two exceptions pass only
with an empty payload. The base asks the list a second time over the exact bytes, before every
write: `Buds::never_sent` is `forbidden::frame_never_sent`, which reads the frame back and
refuses what is on the list, what is no whole frame and what has a payload the two exceptions
do not allow (`../shared/accessory/CONTEXT.md`, "The never-send rule"). So a request that came to
carry such an id is never written, whoever sends it. Two tests go over the closed set besides:
one through every request with every value, listed through exhaustive matches so that a new
variant does not build until it is listed, and one through every control each family takes. A
new request means a new variant, never a caller that passes an id of its own.

## The page

`share/BudsPage.qml` is the Bluetooth panel's Controls page for the earbuds
(`ui/qml/bluetooth/CONTEXT.md` says what it is handed). It is one page the panel scrolls: the
picture, the battery line, then a heading and a card each for Noise, Sound, Controls, Advanced
and About, then Find my earbuds. It builds from the topic alone: a control the entry has as
null or lacks has no row, and a section none of whose rows shows is not drawn. Nothing but the
picture, the battery line and the link's notice shows until `ready`. `BudsPage` holds only the
subpages and makes the page's `Extension` and the Kit's `AccessoryState` (the device's entry,
the calls and the one refusal every part reads; given `buds` as its topic and `buds` as the start
of object names, the noun following the product's kind; `ui/qml/design/parts/accessory/CONTEXT.md`). The
other brands' pages build from the same Kit parts: `AccessorySection`, `AccessorySwitches`,
`AccessoryLevel`, `AccessoryChoices`, `AccessoryCycle`, `AccessoryDiscs`, `AccessoryHeader` and
`AccessoryAbout`. What stays here
is Samsung's own: `BudsMain` (the main page), `BudsNoise` (the discs and their levels),
`BudsTouchHold` (that subpage) and `BudsWords` (each section's switches: control, title, the
sentence under it). Each takes the state as `buds` and reads its controls with
`buds.control(KEY)`.

- The noise modes are discs in the topic's order, each with the glyph of its key (`off`, `anc`,
  `ambient`, `adaptive`); `other` has the three dots. The
  ambient level shows under them while ambient is chosen, and the noise cancelling level while
  noise cancelling is.
- A level is a slider that sends once, when it is let go: every set is a frame to the earbuds,
  and a drag would send one for each step it passes. With `value` null the knob sits at the high
  end, or at the centre for the balance, and no number is shown.
- A section's rows have no glyph before the title: most switches have none that would say
  them, and titles in one card line up only when every row has one or none has.
- Equalizer and Touch and hold open subpages on the page's own `Pages`, inside the panel's
  Controls page, which folds them into its own bar (`holdsNested`): a subpage's title and Back
  show there, and Escape steps back to the page first. A link that stops being `ready` goes back
  to the page, as the lists would be empty, and another device starts on it.
- The Touch and hold subpage lists each side's choices, and under a side that holds noise
  control the modes it switches between. A mode that is one of the last `at_least` ticked
  cannot be unticked, and says so in its tip.
- Equalizer and Touch and hold say their choice in the sub line, not as the row's value: the
  value is cut at 22 characters and takes its room from the title, and two sides that differ
  ("Voice assistant · Noise control") need more. A switch's sentence is a note under the row
  for the same kind of reason: a sub line is one line, cut where the switch begins.
- The switch rows are built once from `BudsWords` and each shows or hides with its key in
  `switches`. A list filtered by the topic would make the rows anew on every publish and lose a
  switch's slide and what it holds.
- A set that fails is said where it was asked: under the discs, in the slider's or switch's
  row, or in the list row that was picked (`AccessoryState.refused`; a list keeps the row it asked
  for), with the cause its code names: `timeout` (the earbuds didn't answer), `failed` (the
  link broke while writing), `unavailable` (no link); any other code has the plain sentence.
  The earbuds send no reason of their own: 0x42 says only the value they hold. `busy` is not said:
  it is core's own answer when too many commands for the extension are waiting, and the pick
  just lets go.

## Decisions

- **Nothing is sent before the first 0x61.** The earbuds push 0x61 once the socket is open
  (medium: NB reads its state on Buds4 Pro without asking, and BT gets battery on Buds3 Pro;
  neither says outright that no host frame is needed first). `link` turns `ready` when the first
  0x61 arrives, since the settings have no value before it. If a pair ever stays at
  `connecting`, the thing to try is what the other clients send first, 0x88 `[1, 2, 34]`
  (medium, GBC), not a poll. SA also answers each 0x60 and 0x61 and sends host details and the
  time; none of that is sent here.

The other decisions are with the code they bind: what a set or a ring waits for and when the
details are asked in `src/buds/CONTEXT.md`, the link's retries and what ends the program in
`../shared/accessory/CONTEXT.md`.
