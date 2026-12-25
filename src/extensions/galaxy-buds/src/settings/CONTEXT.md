# The settings the earbuds hold

What `settings.rs` reads out of 0x61 and 0x42, with `status_layout.rs` (which bytes a family's
status carries), `gestures.rs` and `switch.rs`. The sources (GBC, SA, NB, GB, BL) and the
confidence words are in the extension's `CONTEXT.md`; what each model is offered and why is in
`../model/CONTEXT.md`.

## Extended status

Offsets into the payload of 0x61; byte 0 is the layout's revision. The head is the same on
every model of this service (GBC, SA, NB; each capture carries its model id at 14-17), and
these bytes of it are read on every model:

| Offset | Holds | Set by |
|---|---|---|
| 2, 3, 6, 7 | left %, right %, placement, case % | |
| 9 | equaliser preset | 0x86 |
| 11 | touch and hold, left code in the high nibble | 0x92 |
| 12 | noise mode | 0x78 |

Every other byte is a family's own to read. `status_layout.rs` holds one `StatusLayout` per
family, a list of field, offset and the first revision that has it; a model's `Features` name
its layout, and a field the layout does not place is never read for that model:

| Offset | Holds | Set by | Read on |
|---|---|---|---|
| 10 | gestures, a bit each: 0 pinch and hold, 1 triple pinch, 2 double pinch, 3 pinch, 4 answer or end call, 5 decline call, 6 swipe, 7 touch controls | 0x90 | Buds4, Buds4 Pro |
| 21 | the modes touch and hold switches between, left mask in the high nibble (the Buds4 family's form) | 0x79 | Buds4, Buds4 Pro |
| 23, 24 | ambient level, noise cancelling level | 0x84, 0x83 | Buds2 and Buds4 Pro; Buds3 Pro and Buds4 Pro |
| 25 | left/right balance | 0x8F | all but Buds FE |
| 26 | voice detect | 0x7A | Buds2 Pro, Buds3 Pro, Buds4 Pro |
| 28 | noise controls with one earbud | 0x6F | all but Buds FE; Buds2 from revision 3 (GBC) |
| 34 | in-ear detection for calls, on at 0 | 0x6E | Buds4, Buds4 Pro |
| 46 | pause and resume media | 0x6C | Buds4 Pro |
| 49 | adjust sound to fit | 0xDA | Buds4, Buds4 Pro |
| 52 | siren detect | 0xDE | Buds4 Pro |

- 9, 11 and 12 are parsed on every model and shown only where its `Features` have the control.
  A status that ends before byte 12 is not read at all.
- 10 and 21 are in every model's head, but only the Buds4 family's are read. Byte 21 of the
  older models is in another form (GBC), and their gestures are not offered, so for them
  `Settings` holds neither: there is no value a view could show or a set could send back.
- A placed byte is read only when it is there and the revision has it: a control whose byte is
  missing has no value, is left out of the topic and cannot be set.
- A switch is on at 1 and off at any other byte, as SA reads them; in-ear detection for calls
  is on at 0 and off at any other.
- 25-34 are the same from Buds2 Pro to Buds4 Pro in GBC, and SA and the captures agree where
  they reach. For Buds3 Pro they are GBC's (BL follows it) with no capture of one. Buds4 is
  read by SA with the parser it uses for Buds4 Pro, through byte 59.

## Acknowledgements

0x42 is `[id, value...]`: the id of a set and what the earbuds hold after it, as SA reads it on
the Buds4 family; every model's is read the same way. The byte after the id is never a yes or
no.

- Held as the setting's value: 0x84, 0x83 and 0x8F (the level), 0x86 (presets 0-5; another
  byte is not read), 0x92 (`[left, right]`, with or without the two assistant bytes), 0x90 (the
  eight gestures in the set's order), and the switches 0x7A, 0xDE, 0x6F, 0x6C and 0x6E under
  the rule of their status byte.
- Not read: 0x78 (measured on Buds4 Pro with the frames logged: sets of off and of adaptive were
  both answered `[0x78, 0]`, noise cancelling `[0x78, 1]`, ambient `[0x78, 2]`, and the mode
  changed every time, so the byte does not name the mode; 0x77 and 0x61 do), 0x79 (SA has no
  case for it) and 0xDA (SA keeps its byte apart from the setting).
- 0x90's layout is the least sure: SA leaves its handler before the values are read, and the
  eight-values-then-two-bytes shape is what the code after that return expects. Fewer than eight
  values are not read.
- Measured on Buds4 Pro as well: a two-byte 0x92 `[2, 4]` got no 0x42 and was applied, and an
  equaliser set was answered `[0x86, 0]`.
- One that arrives before the first 0x61 is dropped: there is nothing to change yet.
