# headphones

`Headphones` is the `Accessory` of one device (`../../../shared/accessory/CONTEXT.md`). The bytes are
in `../../CONTEXT.md`. Here: the order of questions, when a set is done and the topic entry.

`headphones.rs` holds the state, the controls and the gating, `headphones/wire.rs` the sequence
bit and what is owed, awaited or held, `headphones/requests.rs` a verb turned into a `Change`,
and `headphones/view.rs` the entry.

## Order of questions

1. Protocol info. Nothing else is asked until its reply says which tables are on.
2. Model name and firmware (products with a source only).
3. Support functions of table 1.
4. Support functions of table 2 (V2 with table 2 on, products with a source only).
5. Per listed feature: battery single, pair, case; codec; noise; equalizer capability, then
   state; upscaling; auto power off choices (V1), then state; each slot's name, then value;
   voice guidance; its volume; Speak-to-Chat, then tuning; pause when taken off.

`to_ask` gives the ACKs owed, one per data frame heard, and, when no command awaits its ACK,
the next command: a held set first, then a read-back, else the first question not yet asked.
The list is worked out anew each time, so a feature's question appears once its function is
heard. Every command carries the device's generation, which `Request::frame` checks its bytes
against (`../forbidden/CONTEXT.md`).

An ACK is taken only while a command awaits and its seq is the other one; the seq then becomes
the ACK's. The first command of a link has seq 0.

## An ACK that does not come

The command that awaits has a time (`wake_at`): `ACK_WITHIN`, 1.25 s, after it was written.
When that time comes (`woke`), `to_ask` gives the same command again with the same seq, and the
wait starts over. After `RESENDS_AT_MOST`, 2, the next `woke` gives the command up: nothing
awaits any more and the seq stays. What follows:

- A set that was given up still has its read-back owed, so the question is asked (after any
  held set) and the topic shows what the device holds.
- A question that was given up is not asked again on this link.
- A handshake nobody answered ends the link: when protocol info is given up with no reply
  heard, or the table 1 support functions with the link not yet `ready`, `woke` calls
  `link_lost`. The base closes the socket and its retries follow (3 s, 6 s, 12 s, then
  `failed`). A reply that came with only its ACK missing keeps the link.
- An ACK that comes late is taken as the ACK of whatever awaits then.

Nothing wakes once the link gave up (`ask_no_more`), is no longer wanted, or ended:
`forget_the_link` makes a new `Wire`, so the seq is 0 again and nothing awaits. That covers a
second socket for a followed device too.

A write that runs out of time calls `ask_no_more`: nothing more is asked or acknowledged, and
sets are refused, until the link ends. Each new link starts over, keeping only the generation
and whether the product has a source.

## Link

- `services_read` with neither service: `unsupported`.
- A protocol reply that does not fit the generation: `unsupported`.
- `ready` once the protocol reply and the table 1 support functions were heard. Readings, and
  table 2's features, arrive after and fill in.

## What is held

A reading is held only for a feature the device lists, and, on a product without a source, only
for the battery. A reply that cannot be shown (a noise or equalizer state of an unknown shape)
clears what was held, which removes the control.

## How a set flows

A set never changes what is held. It is written, the device acknowledges it, the matching
question is asked, and the topic changes when the device replies (or notifies by itself). So the
page shows what the device holds, also when it refused or altered the value.

One command awaits at a time. `take_set` writes a set at once when nothing awaits and nothing
is held (`Taken::Write`). Otherwise the change is held in the `Wire` and the call is answered
`{ok}` (`Taken::Held`):

- One change is held per setting on the device (per read-back question): a newer one replaces
  it in place, so a dragged slider writes its last value only. Held changes go out in the order
  first held, one per freed slot, before any read-back or question.
- A set of one part of a setting (noise mode, level, focus on voice; a Speak-to-Chat tuning
  part; an equalizer band) is made from the newest state asked for: the held change of that
  setting, else the last set of it written whose read-back is not yet acknowledged or given
  up, else the reading. So mode then level in quick succession keeps both.
- A held change, once written, is a command like any other: resent twice, then given up, its
  read-back owed.
- `forget_the_link` drops what is held. Once the link gave up (`ask_no_more`) nothing is taken.

Not covered: a read-back whose reply comes after its ACK. A set of another part of the same
setting made in between is made from the old reading.

`set_request` builds the same request without looking at the wire; the base calls `take_set`.

| Refused when, in this order | `Refused` | Code |
|---|---|---|
| the device is unsupported | `UnsupportedModel` | `bad_request` |
| not `ready`, or the link gave up | `NotReady` | `unavailable` |
| the device does not list the feature | `NotOnThisModel` | `bad_request` |
| the state was never reported (for a switch from a slot, also when no slot has its name) | `NotReported` | `unavailable` |
| the value is not one of those offered | `BadValue` | `bad_request` |
| an equalizer band that does not exist or cannot be set | `NotOnThisModel` | `bad_request` |

There is no `ring_request` here: the base's own answers `NotOnThisModel`.

A noise, sensitivity or timeout set carries the whole state with one part changed, taken from
what is held. Picking Off on V2 keeps the ambient bit; on V1 it sends effect `00` with ncValue
`00`. A level or focus on voice set keeps the mode; on V1 while off it too goes out with effect
`00` and ncValue `00`, whatever ncValue the device reported, as GB sends every off.

## The topic entry

`headphones` is `{ROW_ID: entry}`.

| Key | Shape |
|---|---|
| `link` | `connecting`, `ready`, `failed`, `unsupported` |
| `battery` | `{left, right, case, single}`, percent or null: the base's `Battery::levels`. `single` is for over-ear headphones; the Kit's `AccessoryBattery` draws all four |
| `charging` | `{left, right, case, single}`, booleans: the base's `Battery::charging` |
| `noise` | `{chosen: KEY or null, options: [{key, name}]}` or null, as every choice below: the base's `choices::view`. Keys `off`, `anc`, `wind`, `ambient` |
| `ambient_level` | `{value: 0-20, max: 20}` or null |
| `eq` | `{chosen: KEY or null, options: [{key, name}]}` or null |
| `eq_bands` | `[{control, name, value: 0-max or null, max}]` or null |
| `auto_power_off` | `{chosen, options}` or null |
| `speak_to_chat_sensitivity` | `{chosen, options}` or null. `auto`, `high`, `low` |
| `speak_to_chat_timeout` | `{chosen, options}` or null. `short`, `standard`, `long`, `never` |
| `voice_guidance_volume` | `{value: 0-4 or null, max: 4}` or null. The wire's -2 to +2 |
| `switches` | `{WORD: bool}`: `focus_on_voice`, `upscaling`, `speak_to_chat`, `pause_when_taken_off`, `voice_guidance`, `touch_controls`, `capture_voice`. A key is there only once the device reported it |
| `about` | `[{key, name, value}]`: `model`, `firmware`, `codec`, `multipoint`, each once known |
| `ringing` | always false |

Equalizer keys: `off`, `bright`, `excited`, `mellow`, `relaxed`, `vocal`, `treble_boost`,
`bass_boost`, `speech`, `heavy`, `clear`, `hard`, `soft`, `manual`, `custom_1`, `custom_2`. A
held preset without a name is `other`, shown as "Custom". `eq` shows once the capability is
heard.

Auto power off keys: `never`, `taken_off`, `5_min`, `15_min`, `30_min`, `60_min`, `180_min`. A
held value that is not offered (a time on V2) is listed while held and cannot be set. An
unknown code is `other`, as is an unknown sensitivity or timeout.

`set` controls: `noise`, `ambient_level`, `focus_on_voice`, `eq`, `eq_band_1` to `eq_band_10`,
`upscaling`, `auto_power_off`, `touch_controls`, `capture_voice`, `voice_guidance`,
`voice_guidance_volume`, `speak_to_chat`, `speak_to_chat_sensitivity`,
`speak_to_chat_timeout`, `pause_when_taken_off`. A value is a key, true or false, or a whole
number step. `multipoint` is not a control.
