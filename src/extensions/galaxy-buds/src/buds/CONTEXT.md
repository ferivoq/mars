# One pair of earbuds: the topic entry and what a verb sends

`buds.rs` holds what is known of one pair (`Buds`), `view.rs` makes its entry in the topic and
`requests.rs` turns a verb into a request. The wire side is in the extension's `CONTEXT.md`,
the link's life in `../watcher/CONTEXT.md`.

## Topic

`buds` is `{ROW_ID: entry}`. An entry:

```
link: "connecting" | "ready" | "failed" | "unsupported"
battery: {left, right, case}        percent or null
charging: {left, right, case}       bools
noise: {mode: KEY | null, modes: [{key, name}]} | null
noise_cycle: {left: [KEY] | null, right: [KEY] | null, modes: [{key, name}], at_least: 2} | null
ambient_level: {value: 0-MAX | null, max: 2 | 4} | null
anc_level: {value: 0-4 | null, max: 4} | null
balance: {value: 0-32 | null, max: 32} | null
eq: {preset: KEY | null, presets: [{key, name}]} | null
touch_hold: {left: KEY | null, right: KEY | null,
             options: {left: [{key, name}], right: [{key, name}]}} | null
switches: {WORD: bool} | null
about: [{key, name, value}] | null
ringing: bool
```

- The entry does not say which model it is: nothing reads that, and the controls it lists are
  what the model has.
- A control is null when the model has none or is unsupported. Inside a wrapper the value is
  null until the link is ready. A level's `value` is null too while the earbuds hold one above
  `max`: no step of the page's slider stands for it, and the nearest one would be a guess.
- Once the link is ready, a control whose byte the status did not carry is left out: a level
  or the cycle is null, and a switch has no key. `switches` is `{}` until then, and on a model
  with none.
- `switches` has a key per switch the model has and the earbuds reported: `voice_detect`,
  `siren_detect`, `noise_with_one_earbud`, `adjust_sound_to_fit`, `pause_media`, `in_ear_calls`,
  `media_controls`, `answer_calls`, `decline_calls`. The same words are the controls `set` takes
  with true or false. `in_ear_calls` is true when the detection is on, whatever the byte.
- `media_controls` stands for four gestures (pinch, double pinch, triple pinch, swipe): true
  while any of them is on, and a set turns all four on or off, as SA's one switch does. Pinch
  and hold and the touch-controls bit have no switch and are sent as the earbuds hold them.
- `noise_cycle.left` and `.right` list the modes that side's touch and hold switches between,
  in the order of `modes`. `set` takes `noise_cycle_left` or `noise_cycle_right` with a list of
  `at_least` or more of the model's mode keys, and sends the other side as held.
- `about` is a list in a fixed order: model number, serial number, software version. A detail
  whose two buds agree, or only one of which answered, is one line under the detail's key; one
  that differs is two, `KEY_left` and `KEY_right`, named "(left)" and "(right)". A detail with
  no answer has no line, so the list is empty until the answers come.
- A choice's `key` is what `set` takes and what the value fields hold; its `name` is what the
  page shows. Keys, names and the wire values that are the same on every model sit in one table
  per choice in `choices.rs`.
- A value the earbuds hold that has no key is `other`, named "Custom" for the equaliser and
  "Other" elsewhere. A value held that the list does not offer (`other`, or adaptive on a model
  without it should one report it) is appended to its list while it is held, so the page can
  name what is selected. Touch and hold has a list per side for that: `other` is listed only
  for the side that holds it. Being listed does not make it settable: `set` takes only the
  model's own choices.

## Decisions

- **A frame is read once the model is known.** The link's task hands every whole frame on, and
  `Buds::received` reads it with the model's `Features`: which bytes of 0x61 mean what, and
  whether 0x60 carries charging.
- **The three details are asked once per link**, right after the first 0x61, on models whose
  `Features` say so (the Buds4 family): 0x22, 0x29 and 0x68 with no payload, as SA asks them
  after every 0x61. A write that breaks the stream ends the link, and the next link asks again.
  A write that runs out of time is not tried again on that link, and neither are the details
  after it: each try holds the program's one loop for up to 2 s, and asking again at every
  frame heard would stall it once a frame on a slow link. A lost link forgets the answers and
  what was asked.
- **A set is done once its frame is written to the socket.** The call is answered `{ok}` then,
  and the topic holds the value asked from that moment. A write that fails or runs out of time
  fails the call, and the value asked is not held. Nothing waits for an acknowledgement: some
  sets get none, so a wait for one has the page say a change failed that the earbuds applied.
  Whatever the earbuds report afterwards (a 0x42 that is read, 0x77, a 0x61) replaces what the
  topic holds. Should they not apply a set that gets no report, the topic shows the value asked
  until they next report.
- **A set of a control the status did not report is refused** (`unavailable`): its row is not
  on the page.
- **Controls that share a message are sent whole.** The touch-and-hold sides (0x92), the cycle
  masks (0x79) and the gestures (0x90) each carry the other parts as the topic holds them, which
  right after a set of one part is the value that set asked: setting left then right keeps the
  left.
- **Ringing follows the same rule**: `ringing` is set once the write succeeds, and `ring` is
  answered then. No source shows an answer to 0xA0 or 0xA1. Should the earbuds end a ring on
  their own without sending 0xA1, `ringing` stays true until the next `ring`.
- **Volume on touch and hold needs both sides** on a model that offers it (GBC: "both sides =
  3"). Choosing volume for one side sends it for both; choosing anything else while the other
  side is volume moves that side to noise controls. This pairing rule is ours, in
  `TouchHold::with_action`; Buds2 and Buds2 Pro are the models here that offer volume.
- `retry` on a link that has not failed changes nothing and answers `{ok}`; on an unsupported
  model it is refused.

## Failure codes of the verbs

Only codes core passes on (its `KNOWN_CODES`; any other arrives as `failed`): `not_found` (no
such earbuds), `unavailable` (not `ready`, or a control the earbuds did not report),
`bad_request` (unknown control or value, a control the model lacks, an unsupported model),
`unknown` (no such verb), `failed` (the write broke the stream), `timeout` (the earbuds took
nothing for 2 s; the link is kept), `internal` (a request under an id that is never sent, which
no verb can ask for: the extension's `CONTEXT.md`, "The forbidden ids").
