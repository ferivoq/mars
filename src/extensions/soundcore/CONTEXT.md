# soundcore

The extension behind the Bluetooth panel's page for Anker Soundcore earbuds and headphones. It
talks to them over their RFCOMM control service and publishes the topic `soundcore` (state): one
entry per connected device, keyed by the row id of `bluetooth.devices` (the BlueZ object path).
Verbs: `set {device, control, value}` and `retry {device}`. There is no `ring` ("What is left
out"). `share/SoundcorePage.qml` is the only reader ("The page").

This file holds the protocol: where the facts come from, the service, the frame, the messages
and the ids that are never sent. Where each model keeps what in its state reply, and the sample
replies the tests read, are in `src/CONTEXT.md`. The link's life, the retries, how a set flows
and what a brand supplies are in `../shared/accessory/CONTEXT.md`.

Anker publishes none of this protocol. Everything below was worked out by two other projects.
Nothing here was tried on a device.

## Sources

Facts and numbers only were taken, no code.

| Short | Project | Licence | What it proves |
|---|---|---|---|
| OS | github.com/Oppzippy/OpenSCQ30 | GPL-3.0 | The main source: framing, a state layout per model, set bodies, test packets, some of them packets owners sent in. |
| GB | codeberg.org/Freeyourgadget/Gadgetbridge | AGPL-3.0 | A second, separate implementation for some models. Its tests are built by hand. |

Paths in this file: OS paths are under `lib/src/devices/soundcore/` unless they begin with
`tools/`. GB paths are under `app/src/main/java/nodomain/freeyourgadget/gadgetbridge/`;
`Impl` is `service/devices/soundcore/protocol/impl/v1/SoundcoreProtocolImplV1.java`,
`Q30Protocol` is `service/devices/soundcore/devices/SoundcoreQ30Protocol.java`, and
"coordinator" is the model's file in `devices/soundcore/`.

GB writes a command id as a little-endian number, so its `0x8106` is the wire bytes `06 81`.
This file always gives the two wire bytes in order.

A fact with two sources is one both state. "One source" means only OS has it, unless GB is
named.

## Transport

- One RFCOMM stream. Most models have a vendor service `0cf12d31-fac3-4553-bd80-d6832e7XXXXX`,
  where the last five digits differ per model (OS `lib/src/devices/soundcore.rs:42-49`; GB
  `service/devices/soundcore/SoundcoreDeviceSupport.kt:174-180`).
- The full UUIDs are listed per model in `src/model.rs` and never computed. GB computes them
  from the model number. That gives `b3959` for the R50i NC, while OS's fake device has `b395b`
  (`tools/soundcore-device-faker/devices/a3959.toml:3`). That model is left out, also because OS
  gives its battery 10 steps (`a3959.rs:61`) and GB multiplies by 20.
- Three products use the Serial Port service (`00001101`): Life Q30 (both sources; GB
  coordinator `SoundcoreQ30Coordinator.kt:40-41`), Q20i and Liberty Air 2 Pro (OS fake devices
  `a3004.toml`, `a3951.toml`). No packet names the model, so they are told apart by core's
  product id (`anker-soundcore-life-q30`, `anker-soundcore-soundcore-q20i`,
  `anker-soundcore-liberty-air-2-pro`).
- For those three the base opens the socket itself, with no BlueZ profile: every program that
  registers one for `00001101` shares it, and the socket could go to another of them
  (`../shared/accessory/CONTEXT.md`, "BlueZ"). The vendor services keep their profiles.
- A device that lists none of the services, or lists only `00001101` under another product id,
  is `unsupported`. A vendor service wins over the product id.

## Frame

To the device: `08 EE 00 00 00 | command (2) | length u16 LE | body | sum`.
From the device: `09 FF 00 00 01 | command (2) | length u16 LE | body | sum`.

The length counts the whole frame, so it is the body plus 10. The sum is every byte before it,
added with wrapping. Two sources (OS `common/packet.rs`, `common/packet/checksum.rs:1-5`; GB
`service/devices/soundcore/SoundcorePacket.java:30-34, 99-117`).

Reading (`src/frame.rs`, our own rules):

- A bad prefix, length or sum drops one byte, and the search goes on from the next one.
- A start whose frame is not all there yet does not hold back a whole, valid frame that begins
  later. The later frame is taken and what came before it is dropped.
- The longest frame accepted is 1024 bytes.

## Messages

| Id | Direction | Body | Used for | Source |
|---|---|---|---|---|
| `01 01` | both | asked empty; answered with the state (`src/CONTEXT.md`) | first values | two: OS `common/packet/outbound/request_state.rs`; GB `Impl:49` |
| `01 02` | device | `[host: 0 left, 1 right, pair connected]` | which bud's level counts | OS `common/packet/inbound/tws_status.rs` |
| `01 03` | device | headphones `[level]`; earbuds `[left, right]`, then up to two more, the first the case | battery | two: OS `common/packet/inbound/battery_level.rs:50-64`; GB `Impl:391-395` |
| `01 04` | device | headphones `[charging]`; earbuds `[left, right]` | charging | two: OS `common/packet/inbound/battery_charging.rs`; GB `Impl:398-424` |
| `06 01` | device | the model's sound-mode bytes | modes changed on the device or a phone | two: OS `common/packet/inbound/sound_modes.rs`; GB `Impl:831-859` |
| `06 81` | host | the model's sound-mode bytes | set the sound mode | two, per model below |
| `02 81` | host | `[preset u16 LE, 8 bands]` | Life Q30 equalizer | OS `common/packet/outbound/set_equalizer.rs:3-24` |
| `01 81` | host | `[0 or 1]` | wearing detection | two: OS `common/packet/outbound.rs:47, 51`; GB `Impl:74` |
| `01 83` | host | `[0 or 1]` | touch tone | two: OS `common/packet/outbound.rs:44`; GB `Impl:73` |
| `01 8C` | host | `[0 or 1]` | wearing tone | two: OS `common/packet/outbound.rs:48`; GB `Impl:75` |

These are all that is sent: `01 01`, `06 81`, `02 81`, `01 81`, `01 83`, `01 8C`.

- `01 01` is sent once the model is known, and its answer is waited for 2 s. With no answer it
  is sent a second time, and 2 s after that the link is lost ("No answer to `01 01`"). OS sends
  it three times, waiting 0.5 s, 1 s and 1.5 s (`common/packet/packet_io_controller.rs:108-137`).
- `01 05` is not sent: OS asks it only on models this does not ask it of, and the state reply
  already holds firmware and serial. The Liberty Air 2 Pro's reply holds neither, so its page
  shows none. GB's "extended info" is another command, wire `05 01` (`Impl:50`).
- The LDAC question `01 7F`, the LDAC set `01 FF` and GB's session start `05 81` are not sent.
- The device answers a set with the same command id (OS
  `common/packet/packet_io_controller.rs:111-137`; GB `Impl:294-307`). The answer is not waited
  for and not read. Neither source knows an error or refusal reply, so there is none to show.

## What each model is offered

| Model | Battery | Controls |
|---|---|---|
| Life Q30 | one | noise mode, scene, equalizer presets; firmware and serial |
| Liberty 4 NC | left, right, case | noise mode, strength (5 steps), adaptive, vocal mode, wind noise reduction, touch tone, wearing detection, wearing tone; firmware and serial |
| Liberty 3 Pro | left, right, case | the same, with 3 strength steps |
| Life P3, Life Note 3, P40i | left, right, case | none; firmware and serial |
| P20i, Space A40 | left, right | none; firmware and serial |
| Liberty Air 2 Pro | left, right | none |
| Space One, Space Q45, Q20i | one | none; firmware and serial |

- Life P3 and Life Note 3 share OS's module (`lib/src/devices/device_model.rs:116-117`). Only
  the start of their reply is read. Everything past it has one source, so no control is offered.
- On the P40i and the last three rows only the header of the state reply is read: the battery,
  and the firmware and serial where the model sends them (`src/CONTEXT.md`, "Header-only
  layouts"). So the page has a battery from the answer to `01 01`, before any push. One source,
  OS.
- Space One and Space Q45 do not say in the state reply whether they charge. That comes with
  the first `01 04`.
- OS calls `01 81` auto play and pause on the Liberty 4 NC (`a3947.rs:61-68`); GB calls it
  wearing detection there (`Impl:74`).
- The Liberty 4 NC's strength steps 4 and 5 rest on OS and on its sample, which holds 5. GB
  offers 1-3 (coordinator `SoundcoreEarbudsCoordinator.kt:301`).
- Equalizer presets are those of OS's first table (`common/modules/equalizer.rs:106-259`),
  which GB's match (`service/devices/soundcore/SoundcoreEqualizerPresets.java:28-49`) except for
  Rock. The Q30 layout of `02 81` is OS's: GB reads the same reply layout but never sends it.

## What is left out, and why

| Left out | Why |
|---|---|
| Equalizer on every model but the Life Q30 | `03 86` and `03 87` carry the owner's hearing test result along. `02 83` ends in a computed tail, and OS and GB compute it differently |
| Rock preset | OS's table and GB's differ in bands 7 and 8. It is named when the headphones hold it and cannot be set |
| Custom equalizer bands | not built |
| Button remap (`04 81`) | the high nibble of the action differs per model |
| Button on and off (`04 83`) | the two sources send different bodies |
| Which modes a button cycles (`06 82`) | the order of the bits has one source |
| Gaming mode | the Liberty 4 NC uses `10 85`, one source; `01 87` belongs to models whose state is not read |
| Setting LDAC, auto power off | not built |
| Transportation mode and environment detection (Liberty 4 NC) | one source. Their bytes are sent as held. While the earbuds hold kind 2, "transportation", neither the adaptive switch nor the strength is offered |
| Find my earbuds (`10 89`) | one source (GB `Impl:78`), and it is a loud tone in someone's ears. So there is no `ring` verb |

## One packet per set

OS changes sound modes one field per packet, because some devices reject a change the vendor app
never makes (`common/modules/sound_modes_v2.rs:39-40`). It also says the Q30 goes wrong when the
scene changes outside noise cancellation (`common/modules/sound_modes/state_modifier.rs:36-93`).

So a control that depends on another is in the topic only while that one has a value that lets it
change in one packet:

| Control | Offered while |
|---|---|
| scene | noise cancellation |
| adaptive | noise cancellation, and byte 3 is 0 or 1 |
| strength | noise cancellation and manual |
| vocal mode | transparency |
| wind noise reduction | noise cancellation or transparency |

A set outside that is refused with `Refused::NotWhile` (`bad_request`, "not while ..."):

| Phrase | Refuses |
|---|---|
| noise cancellation is off | scene, adaptive, strength |
| noise cancellation is adaptive | strength |
| noise cancellation is neither manual nor adaptive | adaptive and strength, while byte 3 is not 0 or 1 |
| transparency is off | vocal mode |
| noise cancellation and transparency are off | wind noise reduction |

Vocal mode while transparency is on and byte 2 is neither 0 nor 1 is `NotReported`
(`unavailable`): the mode is right, the byte is not one this knows.

Every set sends the whole body, with the other bytes as held. Choosing a strength keeps the
adaptive nibble.

## What is held

- A set is done when its frame is written. The value asked is held from then on.
- `06 01`, `01 02`, `01 03` and `01 04` replace what they carry. The switches are not pushed.
- A state reply that does not fit the model's layout (too short, firmware not `NN.NN`, serial not
  16 letters or digits, pair host not 0 or 1) is not used. The link is `ready` with no controls,
  so no body is ever built from a misread state.
- `ready` comes with the answer to `01 01`, on every model. A push alone does not do it.
- A level of 0-5 is shown as level times 20 percent. Above 5 it is not shown. Two sources: OS
  `a3028.rs:42` and the builders of the other models; GB `Impl:365-369`.
- While the pair is not connected, the bud that is not the host shows no level.
- A part that shows no level is not shown as charging either.
- The case level comes from the state on the Liberty 4 NC and Liberty 3 Pro, and from the third
  byte of `01 03` on every model listed with a case above. The case is never shown as charging.
- Life Note 3 (A3933) has a case as Life P3 (A3939) has: OS runs both on one module
  (`lib/src/devices/device_model.rs:116-117`) and gives it a case level of 5 steps
  (`a3933.rs:50`). GB does not have the Note 3.
- Headphones publish `battery.single` and `charging.single`, which the shared
  `AccessoryBattery` draws as "Battery".

## No answer to `01 01`

`src/soundcore/question.rs` holds the question's state. The base's timer drives it (`wake_at`,
`woke`; `../shared/accessory/CONTEXT.md`, "What a brand supplies").

- `01 01` is owed while the model is known and no answer was heard on this link. A socket that
  arrives before the device's services are read is asked nothing until the base has read them on
  it; then `01 01` goes out.
- Writing it starts a wait of 2 s (`ANSWER_WITHIN`). Only the state reply ends the wait; a push
  does not.
- When the wait runs out the question is owed again, once (`ASKED_AT_MOST` is 2).
- When the second wait runs out, `woke` calls `link_lost`: what was heard is forgotten, the base
  closes the socket and its retries follow, each with two asks again. The link is `connecting`
  through them and `failed` after the last.
- A question the socket does not take for 2 s (`ask_no_more`) is not written again: the wait is
  due at once, so the next `woke` loses the link the same way.

## Never sent

The list is an allow-list. `forbidden::sendable` passes six commands with these bodies and
nothing else:

| Id | Body |
|---|---|
| `01 01` | empty |
| `06 81` | 4, 6 or 7 bytes |
| `02 81` | 10 bytes |
| `01 81`, `01 83`, `01 8C` | one byte, 0 or 1 |

It does not look at the model. Which model may set what is checked when the request is built
from a verb (`src/soundcore/requests.rs`).

The check runs twice. `Request::frame` asks `sendable` before it builds a frame. The base then
asks `never_sent` over the exact bytes before every write; here that reads the frame back and
refuses it unless it is one whole frame to the device that `sendable` passes
(`../shared/accessory/CONTEXT.md`, "The never-send rule").

`forbidden::NAMED` names ids the sources know that must never go out, for a test to walk. A GB
line is the constant in `Impl` unless a file is given.

| Id | What it does | Why not | Source |
|---|---|---|---|
| `01 89` | power off | disruptive | GB `Impl:94` |
| `0B 85` | enter pairing mode | changes connections | GB `Impl:79` |
| `0B 81`, `0B 82`, `0B 83` | disconnect, connect, forget another host | forget removes a bond | OS `common/packet/outbound/dual_connections.rs:14-22`; GB `Impl:63-65` |
| `0B 84` | two connections at once, on or off | can drop the phone | OS `common/packet/outbound/dual_connections.rs:10`; GB `Impl:66` |
| `0B 01` | list of paired devices | other hosts' names and addresses | GB `Impl:59` |
| `03 86`, `03 87` | equalizer with hearing test | overwrites a personal calibration | OS `common/packet/outbound/set_equalizer_and_custom_hear_id.rs:51-56` |
| `02 83` | equalizer with a computed tail | the sources disagree on the tail | OS `common/packet/outbound/set_equalizer_with_drc.rs:22` |
| `04 82` | reset all buttons | loses the owner's settings | OS `common/packet/outbound/set_button_configuration.rs:34` |
| `04 84` | set all buttons | not safe on every model | OS `common/packet/outbound/set_button_configuration.rs:74` |
| `05 81` | session start | not needed, effects unknown | GB `Impl:52` |
| `09 01` | fit test | starts a test routine; one source | GB `Impl:87` (`0x0109`, sent low byte first) |
| `10 89` | find earbuds | loud tone in the ears | GB `Impl:78` |
| `01 0F`, `0F 01` | voice prompt language | changes the language | OS `common/packet/inbound/chinese_voice_prompt.rs:18`, `tools/wireshark/plugins/soundcore.lua:14` |
| `01 05` | ask firmware and serial | known, not built | OS `common/packet/outbound/request_serial_number_and_firmware_version.rs:9` |
| `01 7F` | ask LDAC | known, not built | OS `common/packet/outbound.rs:52` |
| `01 FF` | set LDAC | known, not built | OS `common/modules/flag.rs:156`; GB `Impl:91` |
| `01 86` | auto power off | known, not built | OS `common/packet/outbound/set_auto_power_off.rs:10` |
| `01 87` | gaming mode | known, not built | OS `common/packet/outbound.rs:43`; GB `Impl:84` |
| `02 86` | surround sound | known, not built | OS `common/packet/outbound.rs:46`; GB `Impl:81` |
| `02 8B` | preset by number | known, not built | GB `Impl:93` |
| `04 81` | set a button's action | known, not built | OS `common/packet/outbound/set_button_configuration.rs:19` |
| `04 83` | button on or off | known, not built | OS `common/packet/outbound/set_button_configuration.rs:56`; GB `Impl:76` |
| `04 86` | touch lock | known, not built | OS `common/packet/outbound.rs:49` |
| `05 01` | GB's extended info | known, not built | GB `Impl:50` |
| `06 82` | modes a button cycles | known, not built | OS `common/packet/outbound/set_ambient_sound_mode_cycle.rs:15`; GB `Impl:69` |
| `10 82` | low battery sound | known, not built | OS `common/packet/outbound.rs:50`; GB `Impl:82` |
| `10 85` | Liberty 4 NC gaming mode | known, not built | OS `a3947/modules/flag.rs:24` |
| `10 86` | sound leak compensation | known, not built | OS `common/packet/outbound.rs:45` |
| `20 81`, `20 82` | volume limit | known, not built | OS `common/packet/outbound/set_limit_high_volume.rs:16-22` |

Neither source documents the ids for factory reset, firmware update or renaming. Only the
allow-list guards against those.

## Topic

`soundcore` is `{ROW_ID: entry}` (`src/soundcore/view.rs`). An entry:

```
link: "connecting" | "ready" | "failed" | "unsupported"
battery: {single, left, right, case}                percent or null
charging: {single, left, right, case}               bools
noise: {chosen: KEY, options: [{key, name}]} | null
anc_scene: {chosen: KEY, options: [{key, name}]} | null
anc_level: {value: 0-MAX | null, max: 2 | 4} | null
eq: {chosen: KEY, options: [{key, name}]} | null
switches: {WORD: bool}
about: [{key, name, value}]
ringing: false
```

`set` takes these control words:

| Control | Value |
|---|---|
| `noise` | `anc`, `transparency`, `normal` |
| `anc_scene` | `transport`, `outdoor`, `indoor` |
| `anc_level` | a number from 0 to `max` |
| `eq` | a preset key: `signature`, `acoustic`, `bass_booster`, `bass_reducer`, `classical`, `podcast`, `dance`, `deep`, `electronic`, `flat`, `hip_hop`, `jazz`, `latin`, `lounge`, `piano`, `pop`, `r_and_b`, `small_speakers`, `spoken_word`, `treble_booster`, `treble_reducer` |
| `adaptive_anc`, `wind_noise`, `vocal_mode`, `touch_tone`, `wear_detection`, `wearing_tone` | true or false |

- `noise`, `anc_scene` and `eq` are the base's choice shape (`mars_ext_accessory::choices::view`),
  and `battery` and `charging` its `Battery`. The lists of choices are here: `AMBIENT` and
  `SCENES` in `src/modes.rs`, `PRESETS` in `src/equalizer.rs`.
- `anc_level` 0 is the device's strength 1.
- A held value with no key is `other`, appended to its list while it is held: "Other" for noise
  mode and scene, "Custom" for the equalizer. A held Rock is `rock`, appended the same way.
- A strength the model does not offer has a null `value`.
- `about` has `firmware`, or `firmware_left` and `firmware_right` when they differ, then
  `serial`.

## Failure codes of the verbs

The mapping is in `../shared/accessory/CONTEXT.md` ("How a set flows"). Here: `not_found` (no such
device), `unavailable` (link not `ready`, or a value the state did not give), `bad_request`
(unknown control or value, a control the model lacks, a dependent control whose parent does not
allow it, `ring`, an unsupported model),
`failed` (the write broke the stream), `timeout` (the device took nothing for 2 s), `internal`
(a request that is never sent, which no verb can ask for).

## The page

`share/SoundcorePage.qml` is the Bluetooth panel's Controls page, built from the Kit's
`Accessory*` parts as the Galaxy Buds page is (`../galaxy-buds/CONTEXT.md`, "The page"). The
noun follows the product's kind (the Kit's `AccessoryState`).

- `SoundcoreMain.qml`: the Kit's `AccessoryHeader`, then Noise, Sound, Controls and
  About. A section with nothing to show is not drawn.
- `SoundcoreNoise.qml`: the noise mode discs, then the strength slider, the scene row and the
  noise switches, each only while the topic has it.
- `SoundcoreWords.qml`: each switch's control word, title and note.
- Equalizer and Noise cancellation mode open subpages. A link that stops being `ready`, or a
  scene that goes away, returns to the main page.

## Decisions

- The service list, the product ids and every offset are fixed tables. Nothing is guessed from a
  model number or a device name.
- A control needs two sources, or one source with a sample packet for that model and bytes that
  leave no doubt. Where the sources disagree it is left out.
- A state that cannot be read gives a page with no controls, not a page with guesses.

The rest is with the sections above: one packet per set, what is held and the allow-list.

## Open points

Nobody could try these, for lack of a device:

- Whether the vendor's phone app, while it holds the link, keeps ours from connecting.
- The Life Q30 sound-mode body: OS sends four bytes, GB three. The OS form is sent.
- The Liberty 4 NC's strength steps 4 and 5.
- The third byte of a pair's `01 03` as the case level: GB reads it so, OS skips it.
- The 2 s given to the answer to `01 01`: longer than any one wait of OS, and no device was
  timed.
