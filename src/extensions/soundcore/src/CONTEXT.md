# soundcore: the state reply

Where each model keeps what in the body of its answer to `01 01`, as `state_layout.rs` reads it,
and the sample replies in `captures.rs`. The sources, how their paths are written and the rest of
the protocol are in `../CONTEXT.md`.

## Captured frames

`captures.rs` holds six state replies from OS's tests. Serial numbers are
replaced with sixteen `0` characters and the checksum matches the changed bytes. Where OS gives
only a body, the header was added.

| Constant | OS file and test | Body bytes |
|---|---|---|
| `LIFE_Q30_STATE` | `a3028.rs`, `example_state_update_packet` | 60 |
| `LIFE_Q30_PIANO_STATE` | `a3028/packets/state_update_packet.rs`, `it_parses_packet_from_github_issue_141` | 67 |
| `LIFE_Q30_LONGER_STATE` | `a3028/packets/state_update_packet.rs`, `it_parses_packet_from_flathub_issue_34` | 70 |
| `LIBERTY_4_NC_STATE` | `a3947.rs`, `test_with_known_good_packet` | 159 |
| `LIBERTY_3_PRO_STATE` | `a3952.rs`, `test_with_packet_from_github_issue_134` | 153 |
| `LIFE_P3_STATE` | `a3933/packets/inbound/state_update_packet.rs`, `it_parses_packet` | 132 |

OS does not say which of these came off a device. Those named after an issue did. No capture of
a push or of an answer to a set is published.

It also holds seven bodies from OS's fake devices (`tools/soundcore-device-faker/devices/`), one
per header-only layout. The header and the sum were added, and the serial replaced the same way.

| Constant | OS fake device | Named there | Body bytes |
|---|---|---|---|
| `P20I_STATE` | `a3949.toml` | soundcore P20i | 88 |
| `P40I_STATE` | `a3955.toml` | Soundcore P40i | 153 |
| `SPACE_A40_STATE` | `a3936.toml` | Soundcore Space A40 | 143 |
| `SPACE_ONE_STATE` | `a3035.toml` | Soundcore Space One | 95 |
| `SPACE_Q45_STATE` | `a3040.toml` | Soundcore Space Q45 | 142 |
| `Q20I_STATE` | `a3004.toml` | Soundcore Q20i | 61 |
| `LIBERTY_AIR_2_PRO_STATE` | `a3951.toml` | Soundcore Liberty Air 2 Pro | 84 |

OS does not say whether a fake device's body came off a device. They show that this reader and
OS's parser agree on the header, not what a device sends. The Liberty Air 2 Pro body has levels
0 and 0 and the bytes 4 and 5 where charging is, so its test writes its own four bytes there.

## Per-model layout

Offsets are in the body of the `01 01` reply (`state_layout.rs`). Every reply must be at
least the minimum length. Longer is fine.

Common values: battery level 0-5; charging is 1; pair status is `[host, connected]`; firmware
is 5 characters `NN.NN`, on earbuds left then right, where one side may be all `00` or all `FF`;
the serial is 16 letters or digits.

| Field | Life Q30 | Life P3, Life Note 3 | Liberty 3 Pro | Liberty 4 NC |
|---|---|---|---|---|
| minimum | 60 | 122 | 140 | 158 |
| pair status | none | 0 | 0 | 0 |
| battery | 0 level, 1 charging | 2 L, 3 R, 4-5 charging | 2 L, 3 R, 4-5 charging | 2 L, 3 R, 4-5 charging |
| firmware | 39 | 6, 11 | 6, 11 | 6, 11 |
| serial | 44 | 16 | 16 | 16 |
| equalizer preset (u16 LE) | 2 | not read | not read | not read |
| sound modes | 35-38 | not read | 121-126 | 126-132 |
| case level | none | not read | 130 | 139 |
| touch tone | none | not read | 127 | 144 |
| wearing detection | none | not read | 128 | 152 |
| wearing tone | none | not read | 136 | 153 |
| checked against | the three Q30 captures | `LIFE_P3_STATE` | `LIBERTY_3_PRO_STATE` | `LIBERTY_4_NC_STATE` |
| OS | `a3028/packets/state_update_packet.rs:58-68` | `a3933/packets/inbound/state_update_packet.rs:94-192` | `a3952/packets/inbound/state_update.rs:76-104` | `a3947/packets/state_update.rs:87-122` |
| GB | `Q30Protocol:29-41` | firmware, serial, battery: `Impl:314-352` | `Impl:314-352` | `Impl:314-352` |

A switch byte that is neither 0 nor 1 is not offered.

Sound-mode bytes:

| Byte | Life Q30 (4) | Liberty 3 Pro (6) | Liberty 4 NC (7) |
|---|---|---|---|
| 0 | ambient: 0 noise cancellation, 1 transparency, 2 normal | same | same |
| 1 | scene: 0 transport, 1 outdoor, 2 indoor | manual strength in the high nibble, adaptive in the low | same |
| 2 | transparency, sent as held | 0 fully transparent, 1 vocal | same |
| 3 | custom level, sent as held | 0 manual, 1 adaptive | 0 manual, 1 adaptive, 2 transportation |
| 4 | | bit 0 wind reduction (bit 1: wind heard) | same |
| 5 | | unknown, sent as held | environment detection, sent as held |
| 6 | | | transportation, sent as held |

- Life Q30: OS `common/packet/outbound/set_sound_modes.rs:19-26`; GB `Q30Protocol:100` sends
  three bytes, `[ambient, scene, 1]`.
- Liberty 3 Pro: OS `a3952/structures.rs:41-52`; GB `Impl:782-828` with the trailer in
  `service/devices/soundcore/devices/SoundcoreLibertyProtocol.java:15-16`.
- Liberty 4 NC: OS `a3947/structures.rs:46-60`; GB `Impl:782-828` with the trailer in
  `service/devices/soundcore/devices/SoundcoreLiberty4NCProtocol.java:14-15`.

## Header-only layouts

Seven models are read for the start of the reply alone: battery, and firmware and serial where
the reply has them. Nothing after that is read, so they get no control. One source, OS; GB has
none of these layouts.

| Model | OS id | minimum | pair status | battery | firmware | serial | OS parser |
|---|---|---|---|---|---|---|---|
| P20i | A3949 | 73 | 0 | 2 L, 3 R, 4-5 charging | 6, 11 | 16 | `a3949/packets/inbound/state_update.rs:57-69` |
| P40i | A3955 | 143 | 0 | 2 L, 3 R, 4-5 charging | 6, 11 | 16 | `a3955/packets/inbound/state_update.rs:85-109` |
| Space A40 | A3936 | 131 | 0 | 2 L, 3 R, 4-5 charging | 6, 11 | 16 | `a3936/packets/state_update_packet.rs:93-112` |
| Liberty Air 2 Pro | A3951 | 84 | 0 | 2 L, 3 R, 4-5 charging | none | none | `a3951/packets/state_update_packet.rs:88-98` |
| Space One | A3035 | 92 | none | 0 level | 2 | 7 | `a3035/packets/inbound/state_update.rs:53-73` |
| Space Q45 | A3040 | 135 | none | 0 level | 2 | 7 | `a3040/packets/state_update.rs:53-72` |
| Q20i | A3004 | 39 | none | 0 level, 1 charging | 2 | 7 | `a3004/packets/state_update_packet.rs:37-41` |

- Each id is in OS's device list with a module of its own (`lib/src/devices/device_model.rs:33,
  41-42, 53, 56, 62, 68` and `93-129`). The names are those of OS's fake devices, and the
  services in `model.rs` are theirs too. Q20i and Liberty Air 2 Pro are known by product id
  (`../CONTEXT.md`, "Transport").
- The first three rows are the header `Earbuds` reads for every pair: pair status, four battery
  bytes (`common/structures/battery.rs:40-65`), two firmwares, serial.
- Byte 1 of Space One and Space Q45 is unknown to OS (`take(1usize)`), so it is not read as
  charging. On the Q20i it is (`common/structures/battery.rs:98-110`).
- The minimum is the shortest body OS's parser takes: the sizes of its fields added up, without
  the optional ones at the end of the Liberty Air 2 Pro's (`state_update_packet.rs:102-106`).
  Each sum was checked against the fake device's body, which is that long plus its padding.
- Not read, though OS has them: the P40i's case level at 37 and the Space A40's at 124, which
  has 10 steps there (`a3936.rs:65`); the second pair of levels, 0-9, that a newer Liberty Air 2
  Pro adds at 86 (`a3951/state.rs:36-40`). OS shows that model's first pair, as this does.
