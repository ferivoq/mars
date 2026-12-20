# A device's call on the laptop (`calls/`)

Device → laptop, and one press back. The app posts a call from the phone's ongoing-call
notification; the laptop serves it to mars-shell's Inbox as the call card. Sound is not here:
answering from the laptop's speakers is a later step; this one shows the call and presses the
phone's own buttons (`../../../CALLS.plan.md`, "Step 2 contract").

## Packets

Device → laptop:
- `mars.call {key, state: "ringing"|"active", name, number?, video, since?, can: [..]}`: posted or
  changed. `key` is the notification key (at most 512), `name` 300 characters, `number` 64
  (control characters dropped); no name falls back to the number, then "Unknown". An unknown
  `state`, no key or a wrong type drops it. `since` is ms; without it the laptop's clock at the
  first packet of an active call counts. `can` lists the intents the notification carries
  (`answer`, `decline`, `hang_up`); Samsung's may carry only `hang_up`, even while ringing.
- `mars.call.ended {key}`: that call's notification went away; other calls of the device stay.
- `mars.call.active {keys}`: the device's full set, sent after each snapshot; the device's calls
  whose key isn't listed are dropped.
- `mars.call.pressed {key, what, done, needs?: "open_here"|"unsupported"}`: the answer to a press.

Laptop → device: `mars.call.press {key, what: "answer"|"decline"|"hang_up"}`.

All five are in `mars.capabilities`.

## Held calls

Calls are kept in memory per (device, key). Dropped on `mars.call.ended`, by a `mars.call.active`
that doesn't list them, when the device's link ends (checked on every devices change) and when it
is forgotten. Of all held, the ringing one shows, else the newest. A new `mars.call` replaces the device's call and clears `note`.

## The bus

The daemon owns `org.mars.Inbox.Phone` on the session bus, always (a laptop with no phone has
`Call` empty and `Chats` false, which core leaves out of accounts, bar count and recent chats),
at `/org/mars/Inbox`, interface `org.mars.Inbox1`.
- Properties: `State` "connected", `Unread` 0, `Chats` false, `Account` the name of the device
  whose call shows (empty without), `Call` an `a{sv}`. PropertiesChanged for `Call` and `Account`
  when the shown call changes.
- `Call`: `{id: key, state, name, line: number, since: s, video, phone: true, answer, decline,
  hang_up, note?}`; an empty dict without a call. `answer` is true while ringing when `can` has it
  (a call with only `hang_up`, which Samsung's ringing notification may carry, hides it).
  `decline` is true while ringing when `can` has `decline` or `hang_up` (the app falls back to the
  hang-up intent); `hang_up` while active when `can` has it. `note` is set after a failed press
  (below) and cleared by the next `mars.call` of that call.
- `Answer()`: sends `.press` "answer". When the call can't be answered it sends nothing and fails
  with "This call can only be answered on the phone"; a full queue fails with "Calls are busy".
- `HangUp()`: "decline" while ringing, "hang_up" while active; fails when the queue is full.
- The queue holds 64 events; a packet that finds it full waits for room instead of being dropped.

## A press that fails

Presses are tracked by (device, key, what) in `../presses.rs` (shared with notifications), 15 s each.
The card disables its buttons on a press and re-enables them when the Call dict changes, so each
failure sets `note` on the Call dict (PropertiesChanged) beside a desktop notice:
- `.pressed` with `needs: "open_here"` -> "Turn on Open notifications here on <device> to answer
  from this laptop", `note: "open_here"`.
- `needs: "unsupported"` (Android below 14, or a laptop without the marker) -> "<device> can't be
  answered from this laptop", `note: "unsupported"`.
- `done: false` with no `needs` -> "<device> couldn't press that", `note: "not_pressed"`.
- No `.pressed` in 15 s -> "<device> didn't answer", `note: "no_answer"`.
- The link is gone at the press -> "<device> isn't connected" (no note: nothing is waiting).

Contents are never logged.
