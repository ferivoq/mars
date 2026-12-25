# forbidden

What is never sent to the headphones, and the only shapes that are. The protocol and its sources
(GB, MDR, PB; T1 and T2 are the two command tables) are in `../../CONTEXT.md`.

Two rules in `forbidden.rs`, both applied to every command with the generation of the device it
goes to. It must have a shape on that generation's list (`SENT_V1`, `SENT_V2`), and it must not
be on the never-send list (`on_the_list`). Anything else is refused.

## The never-send list

Table 1:

| Refused | What it does or gives away |
|---|---|
| `0f` | V2 test command |
| `1c` | V1 Bluetooth device info: a BLE hash and the device's address |
| `24` | V2 power set: power off `24 03 01`, factory power off `24 03 ff`, link control `24 07` |
| `2e` | V1 link control |
| `64` | noise control status set (test modes) |
| `98` | any answer to an alert. A positive one reboots (`98 00 16 01`) or disconnects (`98 00 06 01`, V1 `98 01 02 01`) |
| `c4` | turns on the operation log notifier |
| `ff` | V1 test command |
| `22` on V1, and on V2 of any length but 2 | V1 power off `22 00 01` |
| `66` or `68` with second byte `40` | noise cancelling test mode |
| `f8 09` | factory reset |
| `f8 0b` | face tap test mode |
| `f8 04` on V2, and on V1 unless 5 bytes with third byte `01` | V2 voice assistant change, which reboots |
| `30` to `3f` | firmware update; `36` also reads the serial number, a device-binding id and the nation code |
| `40` to `4d` | LE Audio |
| an empty payload | not a command |

Table 2:

| Refused | What it does or gives away |
|---|---|
| `34` | pairing mode on or off |
| `36` | the paired devices, with their names and addresses |
| `38` | source switching settings |
| `3c` | connect, disconnect or unpair a paired device; source switch |
| `60` to `69` | LE Audio |

Sources: GB `factoryReset()`, `powerOff()`, `reboot()`, `setConnectTwoDevices()`; MDR command
enums, `AlertMessageType`, `PeripheralSetExtendedParam*`, `HeadphonesV1.cpp:161-220`, XM3
captures; GB and MDR on the voice assistant reboot. No source has a rename command. `[02 00]`
and the LE Audio identity key (T2 function `63`) are refused because no shape allows them.

## One id, two meanings

Two ids mean one thing on V1 and another on V2, which is why the lists are per generation:

- T1 `f8 04 01 <code> <last>` (5 bytes) is the V1 auto power off set. On V2 `f8 04 ...` sets the
  voice assistant, which reboots. So `f8 04` passes on V1 alone, in that one shape.
- T1 `22 <kind>` (2 bytes) is the V2 battery question. On V1 `22` is power off (`22 00 01`). So
  `22` passes on V2 alone, in that one shape.

## The shapes

Each list holds only what that generation's code builds: the leading bytes and the whole payload
length, in the list's order.

V1 (`SENT_V1`):

```
T1 00 00 (2)    T1 04 01 (2)    T1 04 02 (2)    T1 06 00 (2)    T1 10 00 (2)
T1 10 01 (2)    T1 10 02 (2)    T1 18 00 (2)    T1 50 01 01 (3) T1 56 01 (2)
T1 58 01 (4)    T1 66 02 (2)    T1 68 02 (8)    T1 d0 d1 01 (3) T1 d0 d2 01 (3)
T1 d0 d3 01 (3) T1 d6 d1 (2)    T1 d6 d2 (2)    T1 d6 d3 (2)    T1 d8 d1 01 (4)
T1 d8 d2 01 (4) T1 d8 d3 01 (4) T1 e6 02 (2)    T1 e8 02 00 (4) T1 f0 04 (2)
T1 f6 04 (2)    T1 f8 04 01 (5) T2 46 01 01 (3) T2 48 01 01 (4)
```

V2 (`SENT_V2`):

```
T1 00 00 (2)    T1 04 01 (2)    T1 04 02 (2)    T1 06 00 (2)    T2 06 00 (2)
T1 12 02 (2)    T1 22 00 (2)    T1 22 01 (2)    T1 22 02 (2)    T1 22 08 (2)
T1 22 09 (2)    T1 22 0a (2)    T1 26 05 (2)    T1 28 05 (4)    T1 50 00 01 (3)
T1 56 00 (2)    T1 58 00 (4-14) T1 66 17 (2)    T1 68 17 01 (7) T1 d0 d1 01 (3)
T1 d0 d2 01 (3) T1 d0 d3 01 (3) T1 d0 d4 01 (3) T1 d6 d1 (2)    T1 d6 d2 (2)
T1 d6 d3 (2)    T1 d6 d4 (2)    T1 d8 d1 00 (4) T1 d8 d2 00 (4) T1 d8 d3 00 (4)
T1 d8 d4 00 (4) T1 e6 01 (2)    T1 e8 01 (3)    T1 f6 01 (2)    T1 f6 0c (2)
T1 f8 01 (3)    T1 f8 0c (4)    T1 fa 0c (2)    T1 fc 0c (4)    T2 46 01 (2)
T2 46 20 (2)    T2 48 01 (3)    T2 48 20 (4)
```

The shapes cannot tell which general setting slot holds multipoint; the code builds a slot set
only for the two named switches.

## Where the checks run

1. While building. `Request` is closed (an ACK, or a `Command` that asks a `Query` or sets a
   `Change`) and a command carries the generation of the device it was made for. `Request::frame`
   is the only builder of bytes, and it asks `sendable(generation, table, payload)` first. This is
   the check that knows the generation.
2. Over the bytes. The base asks `frame_never_sent` before every write: only one whole frame that
   re-encodes to the same bytes, holding an empty ACK or a command, is written. The base's
   `never_sent(frame)` has no device, so this check cannot know the generation: a command passes
   when either generation's `sendable` passes it. What is dangerous on both generations is
   refused here too. The two ids above are not: `22 <kind>` and `f8 04 01 <code> <last>` pass this
   check for any device, and only check 1 keeps them from the wrong generation.
