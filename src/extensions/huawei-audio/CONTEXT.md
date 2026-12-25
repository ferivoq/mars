# huawei-audio

The extension behind the Bluetooth panel's page for Huawei FreeBuds, FreeClip and FreeLace and
HONOR Earbuds. It talks to them over RFCOMM on the plain Serial Port service and publishes the
topic `earbuds` (state): one entry per connected device, keyed by the row id of
`bluetooth.devices` (the BlueZ object path). Verbs: `set {device, control, value}` and `retry
{device}`. There is no `ring`: `share/manifest.toml` does not list it (see "Skipped").
`share/HuaweiPage.qml` is the only reader ("The page", below).

This file holds the protocol: where the facts come from, the transport, the frame, the messages
and what is never sent. The rest is beside the code it is about:

- `src/model/CONTEXT.md`: what each product id is offered and why.
- `src/earbuds/CONTEXT.md`: the topic entry, how reads are asked, what a set does.
- `../shared/accessory/CONTEXT.md`: what every RFCOMM accessory extension shares and this one
  builds on: how the socket is opened, the link's retries, the set flow, what the brand
  supplies.

The vendor publishes none of this protocol and nothing here was tried on a device.

## Sources

Facts and numbers only were taken. No code was copied.

| Short | Project | Licence | What it proves |
|---|---|---|---|
| OFB | github.com/melianmiko/OpenFreebuds at 48f6b3e | GPL-3.0 | The main reference, about 20 models, most added by different contributors. Frames captured from devices for FreeBuds SE 4 ANC (`openfreebuds/driver/huawei/test/test_buds_se4.py`) and FreeBuds 7i (`test_buds7i.py`); `test_gestures.py` holds real frames with no model named. Many other test frames are built by its own encoder and prove nothing about a device. |
| GB | codeberg.org/Freeyourgadget/Gadgetbridge at fa2d43f | AGPL-3.0 | An independent client (its own structure, some different tag choices) for FreeBuds Pro, 5i, 6, FreeClip 2 and FreeArc. Its tests hold no earbud captures. |
| OMA | github.com/ncr/omarchy-headphones at a342576 | MIT | Battery only, read only, with captures from FreeBuds SE 2 and SE 3 (`docs/captures/`). The best evidence for how the transport behaves. |

Where to look: in OFB `openfreebuds/driver/huawei/` (`package.py`, `utils.py`, `handler/*.py`,
`driver/per_model/*.py`), `driver/generic.py` and `docs/devices/*.md`; in GB
`devices/huawei/packets/Earphones.java`, `devices/huawei/HuaweiPacket.java`, `HuaweiTLV.java`,
`util/CheckSums.java` and `service/devices/huawei/`; in OMA `PROTOCOL.md`, lines 2728-2862.
`github.com/RodiAda/kde-headphones` derives from OFB and is not counted as a source.

A control is built only when two of these agree on its bytes, or one has a capture from a device
with unambiguous bytes. Which models get it is a second question (`src/model/CONTEXT.md`).
Confidence below: high = two sources or a capture; medium = one source, no capture.

## Transport

- RFCOMM under the Serial Port UUID `00001101-0000-1000-8000-00805f9b34fb`; there is no vendor
  UUID (GB `HuaweiFreebudsSupport.java:67`; OMA `PROTOCOL.md` 2738-2741 and
  `huawei-freebuds-se-2-bluetoothctl.txt`; OFB `openfreebuds_backend/darwin/_sdp.py:123-155`).
  The base finds the channel from the device's service record. OFB uses fixed channels
  instead: 16 on FreeBuds 4i, 5i, SE, FreeLace Pro and the HONOR Earbuds 2 family
  (`driver/generic/spp.py:18`), 1 on the rest.
- The base opens the socket itself, with no BlueZ profile: every program that registers one
  for this UUID shares it, and the socket could go to another of them
  (`../shared/accessory/CONTEXT.md`, "BlueZ").
- The earbuds take one client at a time. SE 2 refused every attempt while the phone held the
  channel and took one at once with the phone off (OMA 2784-2787). Here that shows as
  `connecting` through the retries, then `failed`.
- A device whose `Device1.UUIDs` lacks 0x1101 is `unsupported`.
- No handshake, no authentication, no encryption, no keep-alive (OMA captures; OFB
  `driver/generic.py:50-64`). When the socket opens, SE 2 and SE 3 send an empty `01 06` once
  (`5A 00 03 00 01 06 3E BD`), and SE 2, SE 3 and SE 4 push the battery (`01 27`) unasked.
- SE 3 ends the link when the lid closes on a bud and takes a new one 2 s later (OMA
  2839-2843); the base's retries cover it.

`src/captures.rs` holds published frames for the tests, byte for byte from OMA's capture files
and OFB's tests; OFB does not label every one of its frames as from a device. No frame with a
serial number or a device name is among them.

## Frame

`5A | length u16 BE | 00 | service | command | TLVs | CRC u16 BE`

- `length` counts from the `00` through the last TLV byte, so a frame is `length + 5` bytes (OFB
  `package.py:79-129`; GB `HuaweiPacket.java:938-956`; OMA 2743-2752).
- A TLV is `tag | length | value`. A read asks for a tag by sending it with length 0.
- CRC-16/XMODEM (polynomial 0x1021, start 0, no reflection, no final XOR) over every byte from
  `5A` through the last TLV byte, high byte first (OFB `utils.py:7-34`; GB
  `CheckSums.java:66-76`; OMA 2747-2749). OFB does not check it on receive; GB does, and so
  does this.
- Worked example, the battery read, captured by OMA (SE 2, SE 3) and OFB (SE 4):
  `5A 00 09 00 01 08 01 00 02 00 03 00 FB B9`.
- The byte after the length is the slice flag. GB reassembles 1, 2 and 3 (first, middle, last,
  each with an index byte, `HuaweiPacket.java:379-414`, `875-936`); OFB refuses them
  (`package.py:108`) and no earbud capture has one. A frame with a flag other than 0 is dropped.
- GB writes a TLV length as a VarInt, seven bits to a byte with the high bit meaning more
  (`HuaweiTLV.java:448-495`); OFB uses one byte. The two agree under 128, which every captured
  value is. A length of one or two bytes is read; values are written under 128 bytes only.
- A body over 1024 bytes is not a frame.
- Reads split and join frames freely (OFB `test_framing.py:10-28`, `test_spp_recv.py:31-32`).
  Bytes before a `5A` are dropped. After a bad length or CRC only that `5A` is dropped, so a
  frame that starts inside is still found, and a `5A` whose frame is not all there does not
  hold back a whole valid one that starts later.

## Requests, answers and pushes

- An answer has the service and command of its request. There is no sequence number and no
  request or answer bit, so only one request per id can be outstanding (OFB
  `driver/generic.py:70-89`).
- An answer may carry tags that were not asked for.
- Pushes seen unasked: `01 06`, `01 27`, `2B 2A` after any noise change including a tap on a
  bud (OFB `test_buds_se4.py`), `2B 03` (wear in tags 8 and 9, the new noise mode in tag 1),
  `2B 5F` (lid, OMA 2766-2772), `2B B4`, `0A 0D` (log text, OMA 2855-2857) and `2B 2C`,
  `2B 8B`, whose meaning nobody knows. What is not listed under "Messages" is ignored.
- A write is answered in one of two shapes:
  - tag `0x7F`, u32 BE `00 01 86 A0` (100000) is success (GB `DeviceConfig.java:879`; OFB
    captures). Anything else there is a refusal.
  - a one-byte status, 0 success: `2B 04` in tag 2, where 3 means not worn (OFB
    `HONOR_Earbuds_S2.md`); gesture writes in tag 3 or 6. `2B A2` answers tag 2 with the new
    value.
- A write may get no answer at all. OFB sends the press and hold and noise cycle writes
  (`2B 16`, `2B 18`) without waiting for one (`handler/action_long_tap_split.py:90-99`,
  `driver/generic.py:70-72`) and says FreeBuds 7 and Pro 5 "don't always ACK" tap writes
  (`handler/abstract/multi_tap.py:117-120`). So every set is read back whether or not it was
  answered (`src/earbuds/CONTEXT.md`, "A set").
- A read can be answered with the `0x7F` result alone and none of its tags. A battery read
  answered that way counts as not answered.
- No source has a table of error codes.

## Messages

H is the computer, E the earbuds. All reads list their tags with length 0.

| Id | Direction | Tags | Meaning and use | Confidence |
|---|---|---|---|---|
| `01 08` | both | read 1, 2, 3 | battery. 1: overall %. 2: left, right, case %. 3: charging, a byte per part in the order of tag 2 (one byte where there is one battery), 1 = charging | high: OFB `handler/battery.py:19-34`, GB `DeviceConfig.java:690-733`, OMA 2759-2762, captures |
| `01 27` | E | as above | battery changed | high (OMA, OFB SE 4 captures) |
| `01 07` | both | read 0-24 | about. 7: software version, 9: serial number, 15: model number | high for 7, 9, 15: OFB `handler/info.py`, GB `DeviceConfig.java:470-505`, OMA capture |
| `2B 2A` | both | read 1, 2 | noise state, tag 1 = `[level, mode]` | high: OFB `handler/anc.py:41-84`, GB `Earphones.java:298-327`, SE 4 and 7i captures |
| `2B 04` | H | 1 = `[mode, level]` | set noise mode or level | high: OFB SE 4, 7i captures; GB `SetANCModeRequest.java`, `SetAudioModeRequest.java` |
| `2B 03` | E | 1 | noise mode changed, when tag 1 is one byte from 0 to 2: `2B 2A` is read again. Any other tag 1 and tags 8, 9 (wear) are ignored | medium (OFB `handler/anc.py:6-19`) |
| `2B 11` | both | read 1 | auto pause held, 0 or 1 | medium (OFB `handler/config_auto_pause.py:19-26`) |
| `2B 10` | H | 1 | set auto pause | high (OFB; GB `Earphones.java:72-82`) |
| `2B 6C` | both | read 2; write 1 | low latency, 0 or 1 | high (OFB SE 4 captures; GB `Earphones.java:222-243`) |
| `2B A3` | both | read 1, answer 2 | sound quality: 0 stable connection, 1 sound quality | high (OFB `handler/sound_quality_preference.py`; GB `Earphones.java:359-389`) |
| `2B A2` | H | 1 | set sound quality | high (OFB; GB `Earphones.java:330-341`) |
| `2B 4A` | both | read 1-8 | equaliser. 2: preset held, 3: preset ids the device offers, 8: custom presets, not used | high for 2, 3 (SE 4 capture) |
| `2B 49` | H | 1 | select a preset | high (SE 4 capture) |
| `01 20`, `01 1F` | read 1, 2; write 1 or 2 | 1 left, 2 right, 3 codes offered | double tap, read and set | capture (SE 4); OFB `handler/multi_tap.py` |
| `01 26`, `01 25` | as above | as above | triple tap | capture (SE 4) |
| `2B 17`, `2B 16` | as above | as above | press and hold | capture (SE 4); OFB `handler/action_long_tap_split.py:40-100` |
| `2B 19`, `2B 18` | as above | as above | the noise modes press and hold switches between | capture (SE 4) |
| `2B 1F`, `2B 1E` | read 1, 2; write 1 and 2 | 1 action, 3 codes offered | swipe, one setting for both buds | capture (`test_gestures.py`); OFB `handler/action_swipe_gesture.py` |

### Noise control

- Mode: 0 off, 1 noise canceling, 2 awareness.
- Level while canceling: 0 general, 1 cozy, 2 ultra, 3 dynamic. Level in awareness: 1 boost
  voices, 2 normal (OFB; GB `SetANCModeRequest.java:35-39`, `SetVoiceBoostRequest.java:32-34`).
  4 is an adaptive awareness on FreeBuds Pro 5 (OFB), not offered.
- The byte order differs: a read gives `[level, mode]`, a write takes `[mode, level]`.
- Setting a mode sends `[mode, 0xFF]`, which keeps the level. Off is `[0, 0]`, the form of GB
  (`Earphones.java:64`) and of OFB's X10 Pro handler; OFB's common handler sends `[0, 0xFF]`
  (`anc.py:94-99`). No capture of an off write exists.
- Levels go in tag 1 (OFB, captured on SE 4 and 7i). GB sends them in tag 2 to FreeBuds Pro
  (`TestHuaweiPacket.java:372-381`), so that model has no level.

### Gesture codes

Each read answers with tag 3, the codes this device accepts, and only those are offered. A code
is one byte; `0xFF` is off.

| Gesture | Codes |
|---|---|
| double and triple tap | 0 voice assistant, 1 play or pause, 2 next, 7 previous, `FF` off |
| press and hold | 10 noise control, 0 voice assistant, 18 volume up, 19 volume down, `FF` off |
| noise cycle | 1 off and canceling, 2 off, canceling and awareness, 3 canceling and awareness, 4 off and awareness |
| swipe | 0 volume, `FF` off |

A noise cycle answer also offers 5-10, which no source names (SE 4 capture). Tag 4 of a tap or
hold read is the in-call action, not used.

## Skipped

| What | Why |
|---|---|
| Custom ten-band equaliser | one capture, but no source says the gain unit or the band frequencies |
| Deleting a custom preset | destructive, never captured (OFB `config_equalizer.py:169-182`) |
| "Symphony" and "Hi-Fi Live" | custom presets the vendor's app writes into the device, not presets the device has |
| Adaptive volume, spatial audio, other `2B B4` switches | no capture; only adaptive volume has two sources, and `2B B4` is one command for every feature id |
| Noise level on FreeBuds Pro | the sources disagree on the tag |
| Noise write on FreeBuds Pro 2, Pro 3, Studio | OFB's device pages mark every feature untested |
| Dual connection | the on or off read has one source; the rest manages other phones and shows their names and addresses |
| In-call tap actions | the device sends no list of what it accepts |
| Wear state | nothing on the page shows it |
| Find my earbuds (`2B 5D`) | GB alone, on FreeClip 2, no capture, and a tone in a worn earbud can hurt hearing |
| Pinch (`2B 92`) | OFB alone, with a different layout per model |
| Voice prompt language | one source, no capture, may start a download on the earbuds |
| HONOR property service (`01 39`, `01 3A`; X10 Pro gestures and equaliser) | one source, one tester |
| FreeLace Pro's noise control, its one press and hold for both sides, its power button | one source, no capture, and the model hangs when written to too soon (`src/model/CONTEXT.md`, "FreeLace Pro"); it has battery and about |
| Equaliser names for ids 1 and 2 on FreeClip and FreeBuds Pro 4 | OFB gives that driver 5 default, 1 bass, 2 treble, 9 voices, against 1 default, 2 bass, 3 treble everywhere else. Only 5 and 9 are named; other offered ids show as "Preset N" |
| Equaliser on FreeBuds Pro 5 and FreeLace Pro 2 | their preset ids have no second source or capture |

## Never sent

| Id | What it does | Source |
|---|---|---|
| `01 0D` | factory reset (a watch command, taken to be shared) | GB `DeviceConfig.java:805-821` |
| service `09` | firmware update | GB `packets/OTA.java` |
| services `28`, `0A`, `2C`, `1C` | file upload, file and log download, ephemeris | GB `FileUpload.java`, `FileDownloadService0A.java`, `FileDownloadService2C.java`, `EphemerisFileUpload.java` |
| `01 01`, `01 0E`, `01 0F`, `01 13`, `01 28` | link parameters, bonding, authentication, the watch pairing exchange | GB `DeviceConfig.java:46-118`, `506-689`, `1037+` |
| `01 39` | writes any HONOR property | OFB `honor_properties.py` |
| `2B 2E`, `2B 2F`, `2B 31` | dual connection on or off, its read, the list of paired devices with names and addresses | OFB `handler/dual_connect/handler.py` |
| `2B 32`, `2B 33` | picks the preferred phone; connects, disconnects or unpairs one | OFB `handler/dual_connect/constants.py:1-6`, `handler.py:152-158` |
| `2B 49` with tag 5 = 2 | deletes a custom preset | OFB `config_equalizer.py:169-182` |
| `2B 5D` | rings the earbuds | GB `requests/SetFindHeadphonesRequest.java` |
| `2B 92` | pinch setup | OFB `handler/config_pinch.py` |
| `2B B4` | feature switches | OFB `handler/feature_switch.py`; GB `Earphones.java:124-186` |
| `0C 01` | sets the voice prompt language | OFB `service_language.py` |

Also never sent: a slice flag other than 0, a value of 128 bytes or more, and anything not
built (renaming, case tones and factory commands have no documented bytes).

`src/forbidden.rs` holds this twice over: `on_the_list` names the ids above, and `SENT` is the
whitelist of each id that is built with the exact tag lists it may carry and the size of every
value: none in a read, one byte in a write, two in `2B 04`. So `2B 49` passes with tag 1 alone,
which leaves out saving and deleting a preset, a tap write passes with tag 1 or 2 alone, which
leaves out the in-call action, and a read id with a value in any tag (`2B 6C` tag 2 with a
byte) is refused, as is a write with an empty value. It is enforced twice: `Request::frame` asks
`forbidden::sendable` before building, and before every write the base asks
`Earbuds::never_sent`, which is `forbidden::frame_never_sent` over the exact bytes: one whole
valid frame and nothing else, no value of 128 bytes or more, and an id and tags that
`sendable` accepts (`../shared/accessory/CONTEXT.md`, "The never-send rule"). `Request` is a
closed set of reads and settings, so no caller passes an id of its own. The tests
(`src/forbidden/tests.rs`) walk every row above and every request the closed set can build.

## The page

`share/HuaweiPage.qml` is the Bluetooth panel's Controls page for these devices, built from the
topic alone with the Kit's `Accessory*` parts
(`ui/qml/design/parts/accessory/CONTEXT.md`). The picture and the battery are up top (the Kit's
battery line draws a single figure too, and a bolt beside a part the entry says is charging),
then sections Noise, Sound, Controls and About. The entry's `noun` is the word in every
sentence that names the device: "earbuds" and "headphones" are said as several ("these
earbuds aren't"), "neckband" as one ("this neckband isn't"), and the sound quality note says
"the neckband may need to reconnect". Until the entry arrives the page says "earbuds".
`HuaweiMain` is the main page, `HuaweiNoise` the noise modes and, under them, the
level row of the chosen mode, `HuaweiWords` the switches' wording. Every list (noise levels,
equaliser, gestures) is the same subpage, `HuaweiMenu`, fed by the entry's `menus`: one list per
part, under the part's name. On and off settings are switch rows. A control the entry lacks has
no row. A set the earbuds refuse is said where it was asked: the entry's `refused` reaches
every part through `AccessoryState.trouble(control)`, and the page copies nothing. Its own two
lines for it are the one under the noise modes and the sub line of a level's row.

## Open questions

What a first device should settle:

- Whether the service record names channel 16 on the models OFB reaches there.
- Which form of the off write the earbuds take, `[0, 0]` or `[0, 0xFF]`.
- What equaliser ids 1 and 2 are on FreeBuds Pro 3, Pro 4 and FreeClip.
- Whether several reads can be outstanding at once; they are sent one at a time.
- Whether a phone with the vendor's app keeps the channel while this computer is the audio
  device.
- Whether a bud's charging byte ever turns 1 (OMA never saw it), and how long the case's byte
  lags the cable.
- Whether the FreeLace Pro's 2 s are needed after the socket opens or after the earbuds
  connect (`src/model/CONTEXT.md`, "FreeLace Pro").
