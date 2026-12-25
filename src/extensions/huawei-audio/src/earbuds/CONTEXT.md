# One device: the topic entry and what a set does

`../earbuds.rs` holds what is known of one device (`Earbuds`) and implements the shared crate's
`Accessory` (`../../../shared/accessory/CONTEXT.md`); `view.rs` makes the topic entry,
`requests.rs` turns a set into a request, `asking.rs` decides the next read and `held.rs` keeps
the values. The wire side is in `../../CONTEXT.md`, the models in `../model/CONTEXT.md`.

## Topic

`earbuds` is `{ROW_ID: entry}`. An entry:

```
link: "connecting" | "ready" | "failed" | "unsupported"
noun: "earbuds" | "headphones" | "neckband"
battery: {left, right, case, single} percent or null
charging: {left, right, case, single} bools
noise: {chosen: "off" | "anc" | "awareness" | "other", options: [{key, name}]} | null
menus: {KEY: {name, parts: [{control, name, chosen: KEY | null,
                             options: [{key, name}]}]}}
switches: {auto_pause, low_latency, sound_quality: bool}
about: [{key: "model" | "software" | "serial", name, value}]
refused: {control: WORD, message?: SENTENCE} | null
```

- A menu's `KEY` is `anc_level`, `awareness_level`, `eq`, `double_tap`, `triple_tap`,
  `long_tap`, `noise_cycle` or `swipe`.
- A part's `control` is the word `set` takes: `anc_level`, `awareness_level`, `eq`,
  `double_tap_left`, `double_tap_right` and the same for `triple_tap`, `long_tap` and
  `noise_cycle`, or `swipe`. Its `name` is "Left earbud", "Right earbud", or "" where the
  gesture has one part.
- `set` also takes `noise` (a mode key) and the three switch words (true or false). Every other
  value is an option's `key`.
- `menus` may be `{}`. `switches` and `about` hold only what was reported.
- `refused` is the shared shape (`../../../shared/accessory/CONTEXT.md`): the Kit says `message`
  under that control, or its own sentence when there is none.
- `noise` and every part are the base's choice shape (`mars_ext_accessory::choices::view`), a
  part with its `control` and `name` beside it, and `battery` and `charging` are the base's
  `Battery`. `../picks.rs` makes the picks of a part from the codes the device offers.
- A held code with no name in the list is `other`, added to that part's options while held. It
  cannot be set. An equaliser id the model has no name for is `preset_N`, "Preset N", and can
  be.
- A menu with nothing to offer is left out.
- A reply without the three-part battery gives `battery.single`, which the Kit's battery line
  draws as "Battery". A model with one battery (`../model/CONTEXT.md`) gets `single` from tag 1
  whatever tag 2 holds. A figure of 0 or above 100 is
  null: a bud reads 0 while the lid is closed on it (OMA `PROTOCOL.md` 2766-2772). The case
  figure comes through a docked bud and can be stale (2773-2782).
- `charging` is true for a part only when the earbuds said it: tag 3 of the battery frame,
  three bytes beside the three figures, each 0 (false) or 1 (true). Any other byte, a tag 3 of
  another size or none is held as unknown and shown as false, and so is a part whose figure is
  null. With the single figure, `single` is true when any byte of tag 3 is 1 and false when
  all are 0 (OFB
  `handler/battery.py:31-32`). OMA saw the case byte follow the cable only through a docked
  bud and stay 1 after the cable left, and the buds' bytes never leave 0 (2773-2782), so the
  bolt on the case can be as stale as its figure.
- A detail of `about` is shown only when it is printable ASCII, cut at the first zero byte.

## Asking

`ready` is the first battery frame, answer or push, that holds the overall figure or the three
parts. The reads go one at a time, in the order battery, about, noise, switches, equaliser,
gestures, each only on a model that has it (`Features::reads`). The next one is given once a frame with the awaited read's id arrives, or
once 3 s have passed.

Four things are timed, all through the base's `wake_at` and `woke` (`asking.rs` holds the
times, `woke` is the only place one of them runs out):

- **The answer to a read**, 3 s from its write. A read that is never answered is passed over,
  not repeated, and its control never shows. Some models answer some reads with nothing (HONOR
  Earbuds S2, gestures and auto pause, OFB's device page), so silence means the control is
  missing, not that the link is broken. A late answer is still taken in. The battery read is
  the exception: when its 3 s run out and no battery was heard at all, the link is given up
  (`link_lost`), so the base closes the socket and its retries follow, and earbuds that never
  say anything end as `failed` with Try Again, not `connecting` for good. A battery answer
  with neither tag 1 nor tag 2 (an error frame) does not end that wait, so it ends the same
  way.
- **A set's own answer**, 3 s from its write: the control's read is then due whether or not
  the earbuds answered the write ("A set").
- **A quiet time before the first write**, on a model that has one (`../model/CONTEXT.md`,
  "FreeLace Pro"). It is timed from each socket followed; until then nothing is asked. A frame heard meanwhile is
  taken in, and can make the link `ready`, but a set is refused as not ready until the time is
  over.
- **A read-back that needs a moment**: low latency is read 1 s after its set was answered (OFB
  waits that long). Every other read-back is due at once.

A write of a read that runs out of time ends all asking, and all waking, until the next link.

A noise, switch, preset or gesture value for a control the model lacks is ignored. A noise mode
change (`2B 03` with a tag 1 of one byte, 0 to 2) makes `2B 2A` due again; a `2B 03` that
carries only wear state does not.

## A set

A set is refused unless the link is `ready`, the model has the control and the earbuds have
reported its value. `bad_request` and `unavailable` follow the base's table.

- Once the frame is written, the entry holds the value asked. The Kit keeps a confirmed pick
  shown until the topic changes, so a value held back until the answer would leave a refused
  pick on screen for good. The write waits in a queue (`pending`) with the values before it.
- Success keeps the value and makes the control's read due (low latency: 1 s later), and that
  answer replaces it.
- A refusal puts the value before back, sets `refused` and also reads again. `2B 04` status 3
  (not worn) carries the message "Put the earbuds in first"; any other refusal has no message.
  The next set of any control clears `refused`, as a new call clears the page's own refusal,
  and so does a link that ends.
- A set that is never answered is read back all the same: the control's read is due 3 s after
  the write (some models answer no gesture write, `../../CONTEXT.md`, "Requests, answers and
  pushes"). When a read sent after the write is answered, the write leaves the queue and the
  entry holds what the earbuds reported. When that read is not answered either, the write
  leaves the queue too and the value asked stays until the earbuds report the control; an
  answer to the write that comes later still is ignored.
- An answer names only its write id, and several controls share one (noise mode and both
  levels; left and right of one gesture). Writes of one id wait first in, first out: an answer
  is of the oldest, so a refusal undoes that set alone, names its control, and leaves a newer
  set of the same id as asked. The control is read once the last write that shares its read
  is answered, or 3 s after the newest of them.
- A read that was already out when the set was written does not end the wait for it: its
  answer may hold the value from before.
- A noise level set carries its mode, so it also switches to that mode.
