# What each model is offered

`model.rs` holds one `Features` per family: its status layout, whether 0x60's charging byte is
read, the noise modes, whether touch and hold has a cycle, the highest ambient level, noise
cancelling level and balance (or none), the equaliser presets (or none), the touch-and-hold
codes and whether 0x92 names assistants (or no touch and hold), the list of switches, and
whether the three details are asked. A model is one more `Features`, with its `StatusLayout`
(`../settings/CONTEXT.md`). Every family has battery and `ring`. The sources and the rule for
offering a control (high, or medium where the one source is SA) are in the extension's
`CONTEXT.md`.

| | Buds2 | Buds2 Pro | Buds FE | Buds3 Pro | Buds4 | Buds4 Pro |
|---|---|---|---|---|---|---|
| ids | 0x0139-0x0141 | 0x0145-0x0148 | 0x014A-0x014B | 0x0154-0x0155 | 0x0163-0x0164 | 0x0167-0x0169 |
| charging | false | false | false | yes | yes | yes |
| noise | off, anc, ambient | off, anc, ambient | off, anc, ambient | and adaptive | and adaptive | and adaptive |
| noise_cycle | null | null | null | null | yes | yes |
| ambient_level | 0-2 | null | null | null | null | 0-4 |
| anc_level | null | null | null | 0-4 | null | 0-4 |
| balance | 0-32 | 0-32 | null | 0-32 | 0-32 | 0-32 |
| eq | yes | yes | null | yes | yes | yes |
| touch_hold | voice assistant, noise, volume, Spotify; two bytes | as Buds2 | null | voice assistant, noise; two bytes | voice assistant, noise; four bytes | as Buds4 |
| switches | noise_with_one_earbud | and voice_detect | none | as Buds2 Pro | noise_with_one_earbud, adjust_sound_to_fit, in_ear_calls, media_controls, answer_calls, decline_calls | all nine |
| about | null | null | null | null | yes | yes |
| sources | GBC, GB, capture | GBC, GB, capture | GBC, BL, capture | GB, BL, MAN, GBC, BT | SA, MAN | SA, NB, GBC, capture |

- The model id is in `Device1.UUIDs`: the UUID starting `d908aab5-7a90-4cbe-8641-86a553db` ends
  in the id as four hex digits (GBC `DeviceSpecHelper`). An id a family has decides alone,
  whatever the product. Ids are one per colour, so one no family has may be a colour newer than
  this table: then, and when the UUID is missing, the row's `product.id` names the family (the
  six `samsung-galaxy-buds...` products above).
- Earbuds neither names a family for are `unsupported`: no RFCOMM connection is opened, so
  nothing is sent or read, battery and every control are null and `ring` is refused. Buds Pro
  (0x012A-0x012D), Buds+ and Buds Live are on another service and the first Buds on another
  frame (the extension's `CONTEXT.md`, "Transport"). Buds3 (0x014D-0x014E), Buds3 FE
  (0x015B-0x015C) and Buds Core (0x0142-0x0143) have GBC as the one source of their battery
  and layout, with no capture, and GBC calls two of them not properly implemented. A wrong
  number is worse than none. No product of any of these names a family.
- GBC also has 0x3801 as an unnamed Buds2; it is in no range here.
- Buds FE: everything past the noise modes (equaliser, touch and hold, levels, balance,
  switches, the charging byte) is GBC's alone.
- Off on Buds2 and Buds2 Pro: the cycle (their 0x79 is three bytes a side, `[noise cancelling,
  ambient, off]` with exactly two set, which the page's "two or more" list cannot say), the
  gestures (their seven-byte 0x90 is GBC's alone), in-ear detection for calls (GB sends 1 for
  on, GBC and SA 0), and the ambient level of Buds2 Pro (GBC says 0-2, the capture holds 3).
- Off on Buds3 Pro: the ambient level (GBC 0-2, BL 0-4), the cycle (GB and BL send the mask
  form, but GBC reads byte 21 in the older form), the gestures (the ninth byte of its 0x90 is
  the earbud lights' value, read at 50 by GBC alone, and the `1` sent here would replace it),
  in-ear detection for calls (as above), siren detect, pause and resume media and adjust sound
  to fit (MAN names them; one source or none for their bytes), and the details.
- Buds4 has no voice detect, siren detect, pause and resume media, ambient level or noise
  cancelling level: SA's feature set for it and MAN have none of them, whatever GBC lists.
- Phone-side features (spatial audio, head tracking, neck stretch reminder) are not offered,
  because the host has no spatializer: 360 audio is processed in the phone's, head tracking
  feeds it the earbuds' sensor stream (0xC2, asked for with 0xC3), and the reminder needs that
  stream and logic on the phone (SA). Their ids (0x7C, 0xC9) and status bytes (35, 38, 42) are
  not sent or read. Gaming mode, boost dialogue and loudness normalization are left out too,
  because they do nothing without the phone: SA pairs the last two with sound effects on the
  phone, GBC shows gaming mode only while the link uses Samsung's own codec, and a live test on
  Buds4 Pro found that none of the three changes anything audible on this host. Their ids
  (0x85, 0x6A) and status bytes (8, 57, 58) are not sent or read either.
