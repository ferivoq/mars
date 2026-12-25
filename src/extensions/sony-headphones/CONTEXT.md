# sony-headphones

The extension behind the Bluetooth panel's page for Sony headphones and earbuds. It talks to them
over their vendor RFCOMM service (the protocol of Sony's Headphones Connect / Sound Connect app,
called MDR by the clients that worked it out) and publishes the topic `headphones` (state): one
entry per connected device, keyed by the row id of `bluetooth.devices`. Verbs: `set {device,
control, value}` and `retry {device}`. There is no `ring`: no source has a find command, so the
manifest does not list it, and the base's `ring` answers `bad_request`.

This file holds the protocol: sources, transport, frame, handshake, features and what is left
out. The rest:

- `src/forbidden/CONTEXT.md`: what is never sent, and the shapes each generation may send.
- `src/headphones/CONTEXT.md`: the topic entry, the order of questions, how a set flows, the
  failure codes.
- `../shared/accessory/CONTEXT.md`: what every RFCOMM accessory extension shares: the BlueZ
  profile, the link's retries, what ends the program, what the brand supplies.

Sony publishes none of this. Nobody on this project has a test device, so every byte sent rests
on the sources below. Hex everywhere; `[a b]` is a payload, T1 and T2 are the two command tables.

## Sources

Facts and numbers only were taken. No code was copied.

| Short | Project | Licence | What it proves and how far to trust it |
|---|---|---|---|
| MDR | github.com/mos9527/SonyHeadphonesClient (`libmdr`), read at commit 6d6296a (2026-12-08) | MIT | The best evidence: every message as a struct, and real packet captures (device side only) from a WH-1000XM3, a WF-1000XM5 and a LinkBuds Clip in `tests/<model>-<firmware>/`, replayed by its CI. Per-model support tables in `docs/device-support/`, several tested on hardware by its maintainers. |
| GB | codeberg.org/Freeyourgadget/Gadgetbridge, read at commit fa2d43f (2026-12-20), `service/devices/sony/headphones/` and `devices/sony/headphones/` | AGPL-3.0 | A shipping Android app, independent of MDR. Capabilities are hard-coded per model. Its tests are hand-built encoder assertions, so they show intent, not device behaviour. |
| PB | github.com/Plutoberth/SonyHeadphonesClient (archived) | MIT | The first reverse engineering, "WH-1000-XM3: Fully works". Noise control and sound position only. |

Files cited by short name: MDR `libmdr/src/Command.cpp` (framing), `libmdr/src/Headphones.cpp`
(sequence and ACK), `HeadphonesV1.cpp` / `HeadphonesV2.cpp` (start-up order),
`include/mdr/Command.hpp`, `include/mdr-c/Base.h` (UUIDs), `include/mdr/Generated/Protocol*.hpp`
(structs and enums); GB `protocol/Message.java`, `SonyHeadphonesProtocol.java`,
`SonyHeadphonesSupport.java`, `protocol/impl/v{1,2}/SonyProtocolImplV{1,2}.java`; PB
`Client/CommandSerializer.cpp`, `Constants.h`.

A feature is built only when two independent sources agree, or one source has a real capture.
MDR's use as a library by other apps does not count as a second source.

## Captured frames

`src/captures.rs` holds frames from MDR's `tests/` folders, the side the device sent only, their
checksums recomputed:

| Device | Firmware | Generation |
|---|---|---|
| WH-1000XM3 | 4.5.2 | V1 |
| WF-1000XM5 | 6.1.0 | V2 |
| LinkBuds Clip (WF-LC900) | 2.0.3, including its equalizer session | V2 |

Frames that carry names, addresses or serial numbers are left out. MDR's WF-1000XM5 session
still holds real paired-device names and addresses in its peripheral frames: never copy those.

## Transport

| Fact | Source |
|---|---|
| Classic Bluetooth RFCOMM, found by service UUID: V1 `96cc203e-5068-46ad-b32d-e316f5e069ba`, V2 `956c7b26-d49a-4ba8-b03f-b17d393cb6e2` | MDR `Base.h:49,51`; GB `BTRFCOMM_UUID_V1/V2`; PB `Constants.h:11` (V1) |
| The channel number differs per device and is found through SDP (BlueZ does it) | PB `linux/LinuxBluetoothConnector.cpp:73` |
| The UUID the device lists says the generation. V2 wins when both are listed | GB `getSupportedService()`; MDR `client/Client.cpp:1180-1246` |
| No keep-alive: no client sends anything periodically | GB; MDR (`TANDEM_KEEP_ALIVE` is named, never sent) |

The generation is not guessed from the model name: MDR's "XM5 and newer are V2" is not exact
(GB has WF-1000XM4 and LinkBuds on V2). `services_read` picks V2, else V1, else the device is
`unsupported`. `LINKED_BY` names V2 first too, because the base connects through the first one
the device lists. A BLE GATT variant exists (MDR `Base.h:52-53`) and is not handled.

## Frame

```
3e | escaped( type:u8 | seq:u8 | len:u32 BE | payload[len] | sum:u8 ) | 3c
```

| Part | Value |
|---|---|
| `type` | `01` ACK, `0c` data of table 1, `0e` data of table 2. `payload[0]` is the command id |
| `sum` | type + seq + length bytes + payload, mod 256, over the unescaped bytes, markers excluded |
| escaping | each `3c`, `3d` or `3e` inside, the checksum included, becomes `3d` then the byte with bit `10` cleared: `3d 2c`, `3d 2d`, `3d 2e` |

Sources: MDR `Command.hpp:6-11`, `Command.cpp:121-128`; GB `Message.java`; PB
`CommandSerializer.cpp:3-6`; all captures check out.

Worked examples:

- First question, seq 0: `3e 0c 00 00 00 00 02 00 00 0e 3c` (`0c + 02 = 0e`).
- XM3 capture `000001`, the protocol reply: `3e 0c 00 00 00 00 04 01 00 40 10 61 3c`;
  `0c + 04 + 01 + 40 + 10 = 61`.
- XM3 capture `000147` has 16000 Hz (`3e 80`) in an equalizer band list: on the wire
  `01 3d 2e 80 54 3c`, summed as `01 3e 80`, checksum `54`.

`Frames` drops bytes before a `3e`, cuts at the next `3c` and takes the last `3e` before it.
Reads may split or join frames anywhere. A frame with a bad checksum, a length that does not
match, an unknown type or a seq above 1 is dropped whole and not acknowledged. More than 4096
unread bytes without an end are thrown away.

## Sequence and ACK

- The seq is one bit. Every data frame, either direction, is answered by an ACK: type `01`,
  empty payload, seq = 1 minus the seq of the frame it answers (MDR `Headphones.cpp:318-321`;
  GB `encodeAck`). XM3 captures: `3e 01 01 00 00 00 00 02 3c` answers a host frame with seq 0,
  `3e 01 00 00 00 00 00 01 3c` one with seq 1.
- The host sends its next command with the seq of the device's last ACK, so it flips after each
  acknowledged command. An ACK with any other seq is stale and changes nothing (MDR
  `Headphones.cpp:323-333`; GB; PB adopts the ACK's seq).
- One command at a time, waiting for its ACK (GB `handleAck`; MDR).
- A command not acknowledged within 1.25 s is sent again with the same seq, twice at most; after
  a third 1.25 s it is given up and the next command may go, with the seq unchanged (GB repeats
  its first question after 1.25 s, twice; MDR resends any command after 1 s, up to 10 times).
- The XM3 sends a reply before the ACK of the question (MDR
  `docs/device-support/WH-1000XM3.md`, hardware). Here a reply is taken whenever it comes.

## Handshake and capability discovery

| Ask | Reply | Notes |
|---|---|---|
| `[00 00]` protocol info | `[01 00 ...]`: V1 4 bytes (XM3 `01 00 40 10`), V2 8 bytes `[01 00 <u32 version> <table 1> <table 2>]`, `00` = enabled (WF-XM5 `01 00 03 00 30 18 00 00`, LinkBuds Clip `01 00 03 00 30 15 00 00`) | MDR `RetProtocolInfo`, `ConnectRetProtocolInfo`; GB `decodeResponse`. A reply of the other generation's length, or V2 with table 1 disabled, makes the device `unsupported` |
| `[04 01]`, `[04 02]` model, firmware | `[05 0x <len> <ASCII>]`: "WH-1000XM3", "4.5.2" | captures. Text over 32 bytes or not printable ASCII is dropped |
| `[06 00]` support functions, T1, and T2 on V2 when enabled | `[07 00 <count> <entries>]`: V1 one byte per entry, V2 two, `[function, priority]` | MDR `RetSupportFunction`, `SupportFunction`; XM3 capture `000023`; WF-XM5 lists `2e` entries on T1 and `0b` on T2. The priority byte is not explained and is ignored |

`[02 00]` (capability info) is never asked: its reply carries what looks like a MAC address.

The device says what it has. `functions.rs` maps a listed function id to a feature:

| Feature | V1 (T1 list) | V2 (T1 list unless said) |
|---|---|---|
| battery single | `11` | `20`, or `28` with threshold |
| battery left and right | `15` | `21`, or `29` |
| battery case | `18` | `22`, or `2a` |
| codec | `13` | `12` |
| noise control | `62` | `6b` |
| equalizer | `51` | `50` |
| upscaling | `e2` | `e2` |
| auto power off | `f4` | `25` |
| general setting slot | `d1`, `d2`, `d3` | `d1` to `d4` |
| voice guidance on/off | `39` | T2 `41` or `42` |
| voice guidance volume | none | T2 `42` |
| Speak-to-Chat | none | `fc` |
| pause when taken off | none | `f1` |

Names of the ids: MDR `ProtocolV1T1.hpp:500-543`, `ProtocolV2.hpp:104-330`. The model name and
firmware need no function. When both the plain and the threshold battery id are listed, the
plain one is asked.

## Features

`NTFY` is what the device sends by itself; it has the layout of the reply. Ids: ask `x6`,
reply `x7`, set `x8`, notify `x9` (battery, codec, capabilities and power differ, as shown).
"Capture" means an MDR capture of the reply.

### Battery and codec (read only)

| What | Ask | Reply, NTFY | Source |
|---|---|---|---|
| V1 battery, `t` = `00` single, `02` case | `[10 t]` | `[11 t <level> <charging 0/1>]`, NTFY `13` | GB `getBattery`; MDR `RetBatteryLevel`; XM3 capture `11 00 64 00`. No case capture |
| V1 battery left and right | `[10 01]` | `[11 01 <L> <Lc> <R> <Rc>]` | GB; MDR. No capture |
| V2 battery, `t` = `00` single, `01` pair, `02` case, `08`, `09`, `0a` with threshold | `[22 t]` | `[23 00 <level> <chg>]`, `[23 01 <L> <Lc> <R> <Rc>]`, the threshold forms with trailing thresholds, NTFY `25` | GB; MDR `PowerRetStatus*`; captures `23 09 00 00 64 00 64 64`, `23 0a 35 00 1e`, `23 09 00 00 40 00 64 64`, `23 0a 3c 00 1f` |
| V1 codec | `[18 00]` | `[19 00 <codec>]`, NTFY `1b` | GB (`AUDIO_CODEC_NOTIFY`); MDR. No capture of the NTFY |
| V2 codec | `[12 02]` | `[13 02 <codec>]`, NTFY `15` | GB; MDR; WF-XM5 capture `13 02 02` |

A level of 0 or above 100 means the bud or case is not there and is shown as no value (GB skips
0). V2 charging: only `01` is charging; `02` unknown and `03` charged are not. Codecs: `01` SBC,
`02` AAC, `10` LDAC, `20` aptX, `21` aptX HD, `30` LC3; another value shows nothing.

### Noise control

V1, gate `62`. Ask `[66 02]`, reply and NTFY
`[67 02 <effect> <ncType> <ncValue> <asmType> <asmId> <level>]`, set
`[68 02 <effect> <ncType> <ncValue> 01 <asmId> <level>]`. Sources: GB `setAmbientSoundControl`
and `SonyProtocolImplV1Test.java:87-122`; MDR `SetNcAsmParam`; PB `serializeNcAndAsmSetting`;
XM3 captures `67 02 01 02 02 01 00 00` (on) and `69 02 00 02 02 01 00 00` (off).

| Byte | Values |
|---|---|
| effect | `00` off; `01` on as the device reports it; `11` on as GB and PB set it, and as sent here |
| ncType | `00` on/off, `02` dual/single/off. Per model, so the reported one is sent back |
| ncValue | `00` ambient; `01` noise cancelling (type `00`) or wind noise reduction (type `02`); `02` noise cancelling (type `02`) |
| asmType | `01` level adjustment. The state is held only when the reply says `01` |
| asmId | `00` normal, `01` voice (focus on voice) |
| level | 0 to 20 |

Wind noise reduction is offered only with ncType `02`. PB sends asmType where GB and MDR put
ncType and its value; GB's changelog records fixing that for the XM3, so GB and MDR are followed.

V2, gate `6b`, inquired type `17` in its 7-byte shape only. Ask `[66 17]`, reply and NTFY
`[67 17 <changed> <on> <ambient> <voice> <level>]`, set `[68 17 01 <on> <ambient> <voice>
<level>]` (the `01` says the change is final; `00` is a slider still moving). `on` and `ambient`
are 0 or 1, level 0 to 20. A longer reply is the disputed wind layout and hides the control.
Sources: MDR `NcAsmSetParamModeNcDualModeSwitchAsmSeamless` and `HeadphonesV2.cpp:104-110`; GB
(same shape); WF-XM5 capture `67 17 01 00 01 00 14` (off, ambient chosen last, level 20).

### Equalizer

| What | Bytes | Source |
|---|---|---|
| capability | ask V1 `[50 01 01]`, V2 `[50 00 01]` (last byte: English). Reply `[51 <type> <values> <steps> <count> (<preset> <name length> <name>)...]` | MDR `EqEbbRetCapabilityEq`; XM3 capture (6 values, 21 steps, 12 presets, empty names), LinkBuds Clip `51 00 0a 0d 08 ...` (10, 13, 8) |
| state | ask V1 `[56 01]`, V2 `[56 00]`. Reply and NTFY `[57/59 <type> <preset> <n> <values>]` | GB; MDR; XM3 captures `57 01 00 06 0a 0a 0a 0a 0a 0a`, WF-XM5 `57 00 a0 06 14 0b 0a 0d 09 0c` |
| set preset | V1 `[58 01 <preset> 00]`, V2 `[58 00 <preset> 00]` | GB; MDR `EqPresetId`, `EqEbbSetParamEq` |
| set bands, V2 only | `[58 00 a0 <n> <v0>...<vn-1>]` | GB `setEqualizerCustomBands` (6 bands); MDR (6 and 10) |

Presets: `00` off, `10` bright, `11` excited, `12` mellow, `13` relaxed, `14` vocal, `15` treble
boost, `16` bass boost, `17` speech, `30` heavy, `31` clear, `32` hard, `33` soft, `a0` manual,
`a1` and `a2` custom. Offered: the capability's list, cut to these names. A value is a step
from 0 to steps - 1, the centre being flat. Six values are Clear Bass, 400 Hz, 1, 2.5, 6.3 and
16 kHz; ten are 31 Hz to 16 kHz. Ten bands rest on MDR and the LinkBuds Clip capture alone (GB
does not have them). Bands show only on V2, when the capability and the state both count 6 or
10 values and the step count is odd and at least 3. Setting one band sends them all with preset
`a0`.

### Settings

"Inverted" means `00` = on, `01` = off.

| Setting | Ask | Reply, NTFY | Set | Source |
|---|---|---|---|---|
| upscaling (DSEE), V1 | `[e6 02]` | `[e7 02 00 <0/1>]` | `[e8 02 00 <0/1>]` | GB; MDR; XM3 `e7 02 00 01` |
| upscaling, V2 (auto or off) | `[e6 01]` | `[e7 01 <0/1>]` | `[e8 01 <0/1>]` | GB; MDR; WF-XM5 `e7 01 01` |
| Speak-to-Chat, V2 | `[f6 0c]` | `[f7 0c <inverted> <preview>]` | `[f8 0c <inverted> 01]` | GB; MDR `SystemSetParamSmartTalking`; WF-XM5 `f7 0c 01 01` |
| its tuning, V2 | `[fa 0c]` | `[fb 0c <sensitivity> <timeout>]` | `[fc 0c <sensitivity> <timeout>]` | GB; MDR `...SmartTalkingModeType2`; WF-XM5 `fb 0c 00 00` |
| pause when taken off, V2 | `[f6 01]` | `[f7 01 <inverted>]` | `[f8 01 <inverted>]` | GB; MDR; WF-XM5 `f7 01 00` |
| auto power off, V1 | `[f6 04]` | `[f7 04 01 <code> <last>]` | `[f8 04 01 <code> <last>]` | GB; MDR `HeadphonesV1.cpp:598-602`; XM3 `f7 04 01 00 00` |
| its choices, V1 | `[f0 04]` | `[f1 04 <count> <codes>]` | | XM3 `f1 04 05 00 01 02 03 11` |
| auto power off, V2 | `[26 05]` | `[27 05 <code> <last>]` | `[28 05 <code> <last>]` | GB; MDR `PowerSetParamAutoPowerOff*`; WF-XM5 `27 05 10 00` |

Sensitivity: `00` auto, `01` high, `02` low. Timeout: `00` short, `01` standard, `02` long, `03`
does not end by itself. Power off codes: `00` 5 min, `01` 30 min, `02` 1 h, `03` 3 h, `04` 15
min (V2), `10` when taken off, `11` never. `<last>` repeats a timed code and is `00` for `10`
and `11` (GB). V1 offers the codes `[f0 04]` lists. V2 offers only `11` and `10`, the two both
sources show.

### General settings

A device has up to four unnamed slots `d1` to `d4`, and which setting sits in which differs per
model. So the slot is asked for its name first, and it is mapped by name, never by number.

| | Ask name | Name reply | Ask value | Value reply, set |
|---|---|---|---|---|
| V1 | `[d0 <slot> 01]` | `[d1 <slot> <format> <len> <name> <len> <summary> <type>]`, boolean type `01` | `[d6 <slot>]` | `[d7/d8 <slot> 01 <0/1>]`, `01` = on |
| V2 | `[d0 <slot> 01]` | `[d1 <slot> <type> <format> <len> <name> <len> <summary>]`, boolean type `00` | `[d6 <slot>]` | `[d7/d8 <slot> 00 <inverted>]` |

Only a boolean with one of these names is used; any other is hidden.

| Name | Shown as |
|---|---|
| `TOUCH_PANEL_SETTING` | switch `touch_controls` |
| `SIDETONE_SETTING` | switch `capture_voice` |
| `MULTIPOINT_SETTING` | a read-only line in About |

Sources: MDR `RetGsCapability`, `GsSetParamBoolean`, `docs/device-support/WH-1000XM3.md`
(XM3 `d2` = touch panel, capture `d7 d2 01 01`); GB; WF-XM5 captures (`d1` = sidetone, `d2` =
multipoint, `d7 d1 00 01`, `d7 d2 00 00`); name replies of both models are in `src/captures.rs`.

### Voice guidance (table 2)

| What | Ask | Reply, NTFY | Set | Source |
|---|---|---|---|---|
| on/off, V1 | `[46 01 01]` | `[47 01 01 <0/1>]` | `[48 01 01 <0/1>]` | GB; XM3 capture `47 01 01 01` |
| on/off, V2 | `[46 01]` | `[47 01 <inverted> ...]` | `[48 01 <inverted>]` | GB; MDR `VoiceGuidanceSetParamSettingMtk`; WF-XM5 `47 01 00 01` |
| volume, V2 | `[46 20]` | `[47 20 <i8> ...]` | `[48 20 <i8> 00]` | GB; MDR `VoiceGuidanceSetParamVolume`; WF-XM5 `47 20 00` |

Volume is -2 to +2; the last byte of its set plays the feedback sound (`00` on). The WF-XM5
reply is 3 bytes; GB's `handleVoiceNotifications` takes only 4 (`47 20 <i8> <x>`), so bytes
after the volume are allowed and ignored.

## What is left out

| Left out | Why |
|---|---|
| V2 noise control type `15` (older V2 such as WF-1000XM4, LinkBuds S) | GB only, and MDR's name for it suggests an extra byte |
| V2 ambient sound without noise cancelling, type `22` | the set is in MDR alone with no capture; GB only reads it |
| V2 adaptive noise control, type `19` (WH-1000XM6) | MDR only, layout not fully read |
| V2 wind and automatic noise cancelling | GB and MDR disagree on the layout |
| V1 equalizer bands | GB only, with an unexplained preset id `ff` |
| V2 equalizer functions `52` and `57` | no capture; only `50` gets the equalizer |
| V2 auto power off without wearing detection (`[26 04]`) | MDR only, no capture |
| V1 Speak-to-Chat and pause when taken off (XM4) | GB only |
| voice guidance of T2 functions `40`, `43`, `44`, `45` | only inquired types `01` and `20` are captured |
| alerts (`99` from the device) | MDR first enables the notifier with a message not sent here, so none is expected. One that comes is acknowledged and never answered |
| volume | the desktop has it already; a second slider is noise |
| sound position and surround (XM2, XM3) | their V1 ids `46` and `48` in table 1 fall in the V2 LE Audio range `40`-`4d` of the never-send list. The range stays refused on both generations: the base's check of the bytes cannot see the generation |
| multipoint writes | changing it disconnects devices and needs an alert answered |
| paired-device list and source switching | personal data and connection management |
| button and touch assignment | one source, unexplained constants |
| NC optimizer, adaptive sound control, listening mode, head gestures, adaptive volume, wide-area tap, connection quality | one source, or only partly working in MDR's tables |
| wearing state (T2 `[32 00]`) | layout not read |
| find or ring | no source has it |

## Never sent

`src/forbidden/CONTEXT.md`: the ids that are refused whatever asks for them, the shapes each
generation may send, and where the two checks run. In short: a command is written only when its
bytes have a shape on the list of the device's generation and are not on the never-send list.

## Products

`functions.rs` lists the 19 mars-devices ids that a source covers:

`sony-wh-1000xm2`, `sony-wh-1000xm3`, `sony-wh-1000xm4`, `sony-wh-1000xm5`,
`sony-wh-1000xm6`, `sony-wf-1000xm3`, `sony-wf-1000xm4`, `sony-wf-1000xm5`, `sony-linkbuds`,
`sony-linkbuds-s`, `sony-wf-c500`, `sony-wf-c510`, `sony-wf-c700n`, `sony-wf-c710n`,
`sony-wh-ch720n`, `sony-ult-wear-wh-ult900n`, `sony-wf-sp800n`, `sony-wi-sp600n`,
`sony-wi-c100`.

For these, what shows is still only what the device lists. Any other product gets the handshake
and the battery its function list names, nothing else: no model, firmware or table 2 question.
WF-1000XM6 and LinkBuds Clip appear in MDR but had no mars-devices row when this was written.

## The page

`share/SonyPage.qml` is the only reader of the topic: the Kit's `AccessoryState` and
`Accessory*` parts, a main page (`SonyMain`, `SonyNoise`) and subpages for the equalizer
(`SonyEqualizer`), Speak-to-Chat (`SonySpeakToChat`) and auto power off. `SonyWords` holds each
switch's title and sentence. A control the entry lacks or has as null has no row. Every battery,
the one of over-ear headphones (`battery.single`) included, is drawn by `AccessoryBattery`.

## Tests

- `src/captures.rs` holds the captured frames and payloads; `frame/tests.rs` and `heard/tests.rs`
  read each one as this file says.
- `request/tests.rs` compares every frame that can be sent with the bytes above, checksums
  included, and checks that each passes the list of the generation that builds it and not the
  other's; `forbidden/tests.rs` walks the whole never-send list and both exceptions.
- `headphones/tests/` plays an XM3 and a WF-XM5 session through the `Accessory` methods
  (handshake, ACKs, sets, pushes, gating, the entry) and two sessions over `FakeBluez`, one of
  them with a first question nobody answers (it takes 1.25 s of real time). `tests/timer.rs`
  runs the wait for an ACK under a paused clock, the handshake that is given up included.

## Open questions

- Whether a device takes a second RFCOMM client while the phone app is connected. No source
  says. It would look like a refused connection or a handshake nobody answers.
- What a device does when its data is not acknowledged. No source says; MDR resends its own
  unacknowledged commands up to 10 times, 1 s apart (`Details.hpp:471-474, 574-592`).
- What a device does with a command it gets twice (its ACK was lost, the command came through).
  No source says. A question would be answered twice and a set applied twice with the same
  value, and the second ACK has a stale seq and changes nothing.
- GB waits 500 ms after connecting before the first question; here it goes out at once. An
  ignored `[00 00]` is given up after three tries and the link is tried again.
- Whether ten-band values carry Clear Bass, and which presets other ten-band models accept (the
  XM6 takes only `30`-`33`, `a0` and the user's own, MDR `WH-1000XM6.md`).
- General setting names are known from the XM3 and WF-XM5 only.
