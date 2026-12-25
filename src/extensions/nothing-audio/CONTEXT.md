# nothing-audio

The extension behind the Bluetooth panel's page for Nothing and CMF by Nothing earbuds and
headphones. It talks to them over their vendor RFCOMM service and publishes the topic
`earphones` (state): one entry per connected device, keyed by the row id of `bluetooth.devices`.
Verbs: `set {device, control, value}`, `ring {device, on}` and `retry {device}`.
`share/NothingPage.qml` is the only reader.

What every RFCOMM accessory extension shares (the BlueZ profile, the link's retries, how a set
flows, what a brand supplies) is in `../shared/accessory/CONTEXT.md`. Nobody here has a device of
this brand: every byte below comes from another project's code or from its published captures.

## Sources

Facts and numbers only were taken; no code was copied.

| Short | Project | Licence | What it proves |
|---|---|---|---|
| OH | github.com/ncr/omarchy-headphones | MIT | Raw captures in both directions, every frame with its CRC: Ear (3), CMF Buds 2, CMF Headphone Pro (`docs/captures/nothing-*.txt`, `PROTOCOL.md` "NT Link"). Device info, battery, noise mode, low latency |
| RW | github.com/r-witz/omarchy-nothing-ear | MIT | A second hardware client (Nothing Ear, Headphone (1)): battery, noise, latency (`nothing-earctl.py`) |
| EW | github.com/radiance-project/ear-web | AGPL-3.0 | The widest id tables and per-model lists, ported from the vendor's app, with no published captures (`res/js/bluetooth_socket.js`, `ear_config_file.json`, `control.js`) |
| GB | codeberg.org/Freeyourgadget/Gadgetbridge | AGPL-3.0 | Independent of EW; one coordinator per model saying what it is offered (`devices/nothing/*Coordinator.java`, `service/devices/nothing/Ear1Support.java`, `NothingProtocolTest.java`) |

A control is built on a model only when OH or RW captured it there, or when EW and GB both name
it for that model. One of EW or GB alone leaves it off.

## Transport

- RFCOMM under service UUID `aeac4a03-dff5-498f-843a-34487cf133eb` (GB `Ear1Support`, EW
  `bluetooth_socket.js`, OH `PROTOCOL.md`, and the SDP dumps beside OH's captures). The channel
  differs per model (15, 16 and 28 were seen), so it is never named: BlueZ resolves it.
- A device whose `Device1.UUIDs` were read and do not list the service is `unsupported`.
- The first connect after pairing is often refused (OH); the base's retries cover it.

## Frame

`55 | control u16 LE | command u16 LE | payload length u16 LE | fsn | payload | CRC u16 LE`.

- The CRC is there only when control bit 0x20 is set: CRC-16/MODBUS (reflected 0xA001, start
  0xFFFF) over every byte before it, low byte first. EW, GB, OH and RW agree, and every captured
  frame in `src/captures.rs` checks out. CMF Headphone Pro pushes under control 0x0300 with no
  CRC (OH `nothing-headphone-pro.txt`), so the reader keys on the bit and never on the device
  type in bits 8-11.
- Everything sent has control 0x0160, the value OH's captures show a host sending to Ear (3),
  CMF Buds 2 and CMF Headphone Pro, and the one EW sends to every model. Its bit 0x40 says
  byte 7 is a sequence number (fsn): GB sets the bit and counts from 0, starting over at 0xFD,
  on the four CMF models it knows (0x0120 with a fixed 0 elsewhere); EW counts 1 to 255 for
  every frame. Here the fsn counts 1 to 0xFC per link, the values both send, one step per frame
  written (`frame::fsn_after`, `earphones/sets.rs`). OH's host frames all carry 01, which is
  why a captured frame equals a link's first frame only. Whether Ear (1) and Ear (2) take
  0x0160 has no capture; a device that answers nothing to it is given up (Decisions, "A link
  that reports no battery").
- A frame from the accessory is read only when the low five bits of its control word are 0
  (GB `isOk`: they are a result code), and its command is matched with bit 15 set, as GB and EW
  both do, so `40 07`, `C0 07` and a push `60 01` or `E0 01` reach the same reader.
- The high byte of a command is its class: `C0` a get, `F0` a set, `40` the answer to a get,
  `70` the acknowledgement of a set, `E0` a push. Only `C0` and `F0` are ever sent.
- A payload longer than 4096 bytes or a wrong CRC drops the start byte and the search goes on.
  A start whose frame has not all arrived holds what follows until it has; the stream is
  reliable, so that only happens mid-frame.

## Messages

| Command | Payload | Used for | Backed by |
|---|---|---|---|
| `C0 06` -> `40 06` | text lines holding firmware, serial and address | asked first; the answer is counted as heard and none of it is kept or logged | OH, RW |
| `C0 07` -> `40 07`, push `E0 01` | `[n, (part, level) x n]`: part 02 left, 03 right, 04 case, 06 the one battery of headphones; level bit 7 charging, the rest percent | battery | OH captures, RW, EW, GB |
| `C0 02` -> `40 02` | `[n, (position, state) x n]`: position 02 left, 03 right, 06 the one body; state 01 ringing | ring state | EW reads it and never asks it; no capture (Decisions, "Ringing") |
| `C0 1E` -> `40 1E`, push `E0 03` | triplets `(kind, value, 0)`: kind 01 the mode, kind 02 the last strength | noise mode | OH captures on three models, RW, EW, GB |
| `F0 0F` | `01 mode 00` | set noise mode | the same |
| `C0 41` -> `40 41`, `F0 40` | `01` on, `02` off; `00` reads as off | low lag mode | OH captures, RW, EW, GB |
| `C0 0E` -> `40 0E`, `F0 04` | answer: byte 2 is 0 or 1; set: `01 01 on` | in-ear detection | EW and GB, no capture |
| `C0 50` -> `40 50`, `F0 1D` | answer: byte 0 the preset; set: `preset 00`, preset 1-7 | equaliser preset | EW and GB (GB's test frame checks out), no capture |
| `C0 4E` -> `40 4E`, `F0 51` | `[on, level]`, level 2, 4, 6, 8 or 10 | Ultra Bass | EW and GB (GB's test frame checks out), no capture |
| `C0 42` -> `40 42` | ASCII text | software version | EW and GB, no capture |
| `F0 02` | Ear (1): `[on]`; CMF Buds Pro 2 and Buds 2 Plus: `[02 left or 03 right, on]` | ring | EW and GB agree for these three models only |

- Mode bytes: 01 high, 02 mid, 03 low, 04 adaptive (noise cancellation at that strength), 05
  off, 07 transparency. Read only, never sent: 00 as off and FE as transparency (EW). Any other
  byte, and a payload that is no run of triplets, is not read.
- Each battery message replaces the whole battery, as EW does: a part it leaves out (a bud in
  the closed case) is unknown from then on. A level above 100 % and an unknown part are skipped.
- Presets: 1 Rock, 2 Electronic, 3 Pop, 4 Enhance vocals, 5 Classical, 6 Custom, 7 Dirac Opteo.
  GB sends 7 for Dirac on CMF Buds Pro 2, Buds 2 and Buds 2a, and EW sends 7 on Buds 2a
  (`MainControl_hoothoot`), so 7 is offered on those three. EW's pages for Buds Pro 2, Buds 2
  and Buds 2 Plus send 0 for their Dirac Opteo button instead; 0 is never sent, and a 0 read is
  shown as Dirac Opteo like a 7. Any other byte is "Other".
- Acknowledgements (`70 xx`) differ per model and carry no state that can be trusted (OH), so
  no state is read from one. Every one OH captured follows a set that took effect (payload
  empty, `00`, or the value set) and repeats the set's fsn. An acknowledgement is the set's
  command without bit 15 under the same fsn (EW `isAckFor`); it only ends the wait for it.

## What each model gets

The model comes from core's `product.id` (the ids of mars-devices) and nothing else: the Fast
Pair id is not read, and neither is the name.

| Product id | Noise strengths | In-ear | Presets | Ultra Bass | Ring |
|---|---|---|---|---|---|
| `nothing-ear-1` | high, low | yes | | | whole |
| `nothing-ear-2` | high, low | yes | | | |
| `nothing-ear`, `nothing-feraligatr` (Ear (3)), `nothing-headphone-1` | all four | | | | |
| `nothing-ear-a` | all four | yes | | | |
| `nothing-cmf-buds-pro-2` | all four | yes | 1-7 | | each side |
| `nothing-cmf-buds-2` | all four | yes | 1-7 | | |
| `nothing-cmf-buds-2-plus` | all four | yes | 1-6 | yes | each side |
| `nothing-cmf-buds-2a` | none: noise cancellation is 01 | | 1-5, 7 | yes | |
| `nothing-ear-stick`, `nothing-ear-open`, `nothing-cmf-buds`, `nothing-cmf-buds-pro`, `nothing-cmf-neckband-pro`, `nothing-cmf-headphone-pro` | no noise control | | | | |
| any other id | battery only | | | | |

Every row but the last also has the battery, low lag mode and the software version.

- Beyond the model, a control shows only once the device answered its get: a model that leaves
  `C0 41` unanswered has no low lag switch (OH: models without it do not answer).
- Left off although one source has it: mid and adaptive on Ear (2) (EW's config only); in-ear
  and Ultra Bass on Nothing Ear, Ear (3), Headphone (1), and Ultra Bass on Ear (a) (EW only);
  ring on the other models (EW sends two bytes, GB one); noise control on CMF Buds, Buds Pro
  and Neckband Pro (EW only) and on CMF Headphone Pro (OH captured all six modes, but no
  per-model list names them).
- Ultra Bass stays off CMF Buds Pro 2 and Buds 2 although EW and GB both have it there: one
  product id covers two chip revisions each, and EW sends them different levels (B172 and B179
  steps of 2 up to 10; B195 and B197 three stages, 0, 5 and 10). Nothing read here tells the
  revisions apart, and a level of the wrong scheme is one no source sends to that hardware.
- What only EW has (personalised noise cancellation, advanced and third-driver equalisers,
  spatial audio modes, mic and call modes, the case light, ear-tip test and the rest of its
  tables) stays off by the two-source rule, however complete EW's table looks.
- Not built at all: gestures (`C0 18`, `F0 03`) and the three-band custom equaliser (`C0 44`,
  `F0 41`), both of which EW and GB agree on without a capture; the Ear-family equaliser
  (`F0 10`, EW only); spatial audio (the two disagree on the payload).

## The never-send list

`allowed.rs` is an allow list: a command passes only if it is one of the nine gets with an
empty payload or one of the six sets with a payload of its documented shape and values. A
frame passes only if it is exactly one whole frame with control 0x0160 holding such a
command; its fsn is not looked at, since every value of it is sent in turn. Everything else is
never sent, and that includes, by name:

| Command | What it does |
|---|---|
| `FC xx` | debug and file transfer, likely firmware (EW) |
| `F0 1C`, `F0 1A` | codec and dual connection: both reboot the earbuds on several models (EW) |
| `F0 1B`, `C0 28` | connects or drops a paired phone by address; lists the paired phones' addresses and names (EW) |
| `F0 14`, `F0 0A`, `F0 0D` | ear-tip test tones, the clock, the case light (EW) |
| `F0 10`, `F0 11`, `F0 15`, `F0 4F`, `F0 50`, `F0 52`, `F0 5C`, `F0 5F`-`F0 61`, `F0 65`, `F0 68`, `F0 6C`, `F0 6D`, `F0 75` | settings one source alone documents |
| `F0 03`, `F0 41`, `C0 18`, `C0 44`, `C0 29` | gestures, custom equaliser, codec flag: not built, so not sent |
| classes `40`, `70`, `E0` | only the accessory sends them |
| factory reset, firmware start, rename | no source documents their bytes, and an unknown command is never probed |

`Request` is a closed set (`Ask` of a `Query`, `Set` of a `Setting`, `Ring`); the base carries
it as `Numbered`, the request with the fsn it goes out under. `Request::frame` is the only
caller of `frame::encoded` outside tests, and it asks `allowed::sendable` before a frame is
built. The base asks `allowed::frame_never_sent` again over the exact bytes. The tests
walk the list above with several payloads, every command from 0x0000 to 0xFFFF sent empty,
every command of the three accessory-only classes, and every request every model can make.

## Topic

```
link: "connecting" | "ready" | "failed" | "unsupported"
battery: {left, right, case, single}     percent or null
charging: {left, right, case, single}    bools
noise: {chosen: "anc" | "ambient" | "off", options: [{key, name}]} | null
anc_strength: {chosen: KEY | null, options: [{key, name}]} | null
eq: {chosen: KEY, options: [{key, name}]} | null
bass_level: {value: 0-4 | null, max: 4} | null
switches: {low_latency?, in_ear?, bass?}
about: [{key: "firmware", name, value}]
find: {each: bool, left: bool, right: bool} | null
ringing: bool
```

- A control is null, and a switch has no key, until the device reported it on this link.
- `noise`, `anc_strength` and `eq` are the base's choice shape
  (`mars_ext_accessory::choices::view`), and `battery` and `charging` its `Battery`. What each
  offers is here: `Kind` and `Strength` in `src/noise.rs`, `Preset` in `src/message.rs`.
- `set` takes `noise` (a mode key), `anc_strength` (`high`, `mid`, `low`, `adaptive`, as the
  model offers), `eq` (a preset key), `bass_level` (0-4), the switches by their keys, and
  `ring_left` / `ring_right` (true or false) where `find.each` is true. `ring` is for the model
  whose `find.each` is false.
- A strength or preset the device holds that the model does not offer is appended to its list
  while it is held and never otherwise, so the page can name and tick the current value (the
  shape every brand's `other` has). It is no choice to move to: `set` refuses it once
  something else is held. Picking it while it is held is answered `{ok}` with nothing written
  (a click on the ticked row, or one made before the device reported a newer pick), and drops
  a pick of that control still waiting to go.
- `bass_level.value` is null while the device holds a level that is none of the five steps;
  the Ultra Bass switch is then refused, since it would have to send that level back.
- `single` is the one battery of headphones (Headphone (1), CMF Headphone Pro); the Kit's
  battery line draws it as "Battery".
- `failed` is also a link that is open and reported no battery in time. There is no `refused`
  key: no refusal by the device is known (Decisions).

## Decisions

- **Device info, then the battery, are asked as soon as the socket is followed**, and the rest
  once any frame was heard. OH and RW ask device info first because a fresh session may ignore
  what follows until then.
- **A battery ask left unanswered for 1 s is made once more**, in case the first came too
  soon, and never a third time (`waits.rs`, the device's timer in the base). OH's captures
  show every answer within about 0.1 s of its get.
- **`ready` is the first battery report**, the one thing every model has.
- **A link that reports no battery within 5 s of the first write is ended as `failed`**,
  whatever else it said: a device that does not take 0x0160 would otherwise stay `connecting`
  for good. The wait also starts when that first write took nothing. What was heard and asked
  is forgotten, and the base's timed retries are not used, since the socket is open and a new
  `ConnectProfile` would change nothing. The base keeps the socket of a link ended this way:
  a battery report that comes later still makes it `ready`, and `retry` owes the first two
  again with both waits started anew.
- **Nothing is asked unless a link is wanted** (`to_ask` is empty when `failed` or
  `unsupported`), so a link given up, or a device whose socket came before its UUIDs said it
  cannot be driven, gets no more gets.
- **Noise mode and low lag mode are held once their frame is written**, and read back: both
  sets were captured on hardware. **In-ear detection, the preset and Ultra Bass are not held
  until the device reports them**: the set is written and its get is owed again. A device that
  does not take the set keeps showing its own value.
- **A read-back is written right behind its set**: `sent` marks the get as owed and the base
  asks `to_ask` after every verb's write, so it does not wait for the acknowledgement (the
  read-back of a set that was kept goes out at the next frame heard). The
  acknowledgement that follows asks nothing more. OH's captures only have a read-back about a
  second after the set, and its client waits half a second; a get straight behind a set has no
  capture.
- **Choosing noise cancellation sends the last strength** the device reported if the model
  offers it, else high (EW does the same; CMF Buds 2a has one strength, 01).
- **The Ultra Bass switch sends the level held, and the level sends the switch held**: the two
  share one payload.
- **A refusal by the device is not shown**, so the entry never carries `refused`. The base
  answers a set once its frame is written, and no capture holds a device turning a set down. A
  frame whose control word carries a result code is dropped unread (GB), acknowledgements
  included; what the code means per command has no source.
- **One set is out at a time** (EW; GB does not wait). A set or a side's ring made while
  another awaits its acknowledgement is kept (`take_set` answers `Taken::Held`), the latest
  per control and in the order made, and goes out from `to_ask` when the acknowledgement
  comes or 2 s have passed (EW's wait; `wake_at`), after which that set is given up and the
  next goes. Gets never wait. Ultra Bass's switch and level are built from the newest of the
  two still on its way. The whole-earbuds `ring` verb has no kept form in the base, so it is
  refused as not ready while a set is out. A write that took nothing drops what is kept.
- **Ringing is held once written, and replaced by each ring state the device reports.**
  `C0 02` is asked on the link and after every ring. EW reads `40 02` (its `readFindState`)
  but never sends `C0 02`, GB has neither, and no capture shows a device answering it: it is
  the one get here that no source sends. So the written ring still shows until a report comes,
  or the ring could never be stopped from the page on a device that stays silent. As in EW,
  position 06 is the whole ring on Ear (1) and the left one on a model that rings a side.

## The page

`share/NothingPage.qml` builds from the topic alone, with the Kit's `Accessory*` parts
(`ui/qml/design/parts/accessory/CONTEXT.md`): the picture and battery line, then Noise control
(the three modes as discs, and a row that opens the strength list while noise cancellation is
chosen), Sound (Equalizer, Ultra Bass and its level, Low lag mode), Controls (In-ear
detection), About, and the find rows: one row on a model that rings whole, one per side on a
model that rings a side. `NothingWords` holds the switches' titles and sentences.

## Tests

- `src/captures.rs`: the frames OH captured, byte for byte (none holds a serial or an address;
  the device-info answer there is built from the documented shape with a zeroed serial), GB's
  two test frames whose CRC is right, and answers built from the documented layouts for what
  has no capture.
- Every captured frame decodes as its source says, every request's bytes equal the captured or
  computed frame, and the state tests go through `Accessory` alone. There is no test over
  `FakeBluez`: the base's own tests cover the loop.
- `src/earphones/tests/timer.rs` runs the two waits under a paused clock (`sent` reads
  `tokio::time::Instant::now()`, `woke` is handed the time), `tests/read_back.rs` holds what a
  set owes once written, `tests/sets.rs` the fsn, the kept sets and the acknowledgement wait,
  `tests/ring.rs` the ring state and `tests/presets.rs` the equaliser's lists.
