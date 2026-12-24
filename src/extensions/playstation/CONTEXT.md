# playstation

Controls for a DualSense or DualSense Edge in the Bluetooth panel. Rows, retries and verbs are
`../shared/accessory`'s; what is here is the controller, reached through the kernel's hidraw node.

## The link (pad.rs, node.rs)

- The node is found by the controller's address: `HID_UNIQ` in `/sys/bus/hid/devices/*/uevent`,
  the same over USB (bus 0003) and Bluetooth (0005). The node can come up to a few seconds after
  BlueZ says connected, and its permission after that, so opening tries for 5 s.
- `71-mars-controllers.rules` gives the person at the seat these two models' nodes, no others: a
  keyboard's node would show what is typed.
- The node is held open but never registered with the runtime: input reports come hundreds of times
  a second and each would wake the program. A full queue costs nothing.
- The node going away is seen as an inotify `ATTRIB` with no links left.

## What is sent (look.rs)

Offsets into the 47-byte common part, each tried on a real DualSense:

| What | Enable | Value |
|---|---|---|
| Light bar | byte 1 bit 2 | 44, 45, 46: red, green, blue |
| Player lights | byte 1 bit 4 | 43, bits 0 to 4, left to right |
| Player light brightness | byte 38 bit 0 | 42: 0 bright, 1 medium, 2 dim |
| Both motors | byte 0 bit 1, byte 38 bit 2 | 2 and 3: level |
| Vibration strength | byte 1 bit 6 | 36, low nibble: 0 full to 7 weakest |

- USB: `0x02`, common, 15 zeros. Bluetooth: `0x31`, sequence in the high nibble, `0x10`, common, 24
  zeros, then a crc32 over `0xA2` and those 74 bytes, little-endian.
- Every change sends the lights and the strength together. `never_sent` refuses any other bit in
  that report: it also drives the speaker, the microphone, the triggers and the motors.
- That report carries byte 0 bit 1 too, without byte 38 bit 2: the motors go on as they were. A
  report with byte 0 bit 1 clear stops them within 0.2 s, whatever else it holds, so a rainbow sent
  without it ended every game's vibration (measured over USB, for a raw report and the kernel's).
- A new vibration strength is followed by a roll from the left motor to the right (`roll.rs`,
  reports of its own every 15 ms), so it is felt when the slider is let go. The slider sends once, on
  release, and a new roll ends the one before. It runs on a blocking thread, which the program waits
  for when it stops: the motors run until told to stop.
- Vibration strength was measured with the controller's own accelerometer over Bluetooth and USB, for a raw
  report and for a game's rumble: each step is weaker, the last about a quarter of full or less (a tenth over USB).
  Byte 36's high nibble changes nothing in the motors; published layouts disagree on which nibble is
  the triggers', so it stays 0.
- The weakest vibration still buzzes, so the page has no Off.
- Colours go through a 2.2 gamma: sent as they are on a screen, orange looks nearly white.
- Rainbow (`rainbow.rs`) sends the look again every 100 ms, the hue taken from the clock (one turn
  in 12 s), so the page draws the same colour with no topic change. Measured over Bluetooth: about
  1.5% of a core. It rests while the light is at 0, or another program has the controller.
- The controller reports none of these back, so the settings are kept in
  `$XDG_STATE_HOME/mars/controllers/ADDRESS.json` and sent 1 s after each connection, once the
  kernel driver has set its own. With no file nothing is sent until the first change.

## Another program (users.rs)

A program holding the node writes its own lights. The extension's unit can't see who holds it, so core
says so in `bluetooth-controllers` (INTERFACE 3.8.2). Until the program lets go nothing is sent and no
change is taken; after that the settings are sent again. Steam holds it as long as Steam runs, and
keeps it: its own light settings and these would fight. A game that uses only the kernel's gamepad
never opens the node, sets no lights, and still gets the chosen vibration strength.

## Turning off (idle.rs, sample.rs)

Over Bluetooth, one input report is read every 30 s. Buttons, sticks, triggers, touch, charging or
a lean of about 3 degrees since the last one count as use. After the minutes chosen, BlueZ is
asked to disconnect it. A report that doesn't read counts as use.
