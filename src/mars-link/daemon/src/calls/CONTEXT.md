# A device's call on the laptop (`calls/`)

Device → laptop, and presses back. The app posts a call from the phone's ongoing-call
notification; the laptop serves it to mars-shell's Inbox as the call card. Decline and Hang up of
a call on the phone press the phone's own buttons; Answer is only ever Bluetooth hands-free: the
call is taken on the laptop, sound and mic here (`../../../CALLS.plan.md`, "Step 2 contract" and
"Step 3 contract"). The notification's Answer is never pressed.

Files: `call.rs` (one device call, its dict, `Own`), `held.rs` (the held calls and the view),
`events.rs` (what the actor is told), `actions.rs` (answer, hang up, mute, release, stop),
`hands_free.rs` (taking the call: link, wait for the call), `answer.rs` (the steps right before
and after `Call1.Answer`), `over.rs` (watching the call here), `transport.rs` and `lines.rs`
(PipeWire's Telephony: its calls, the call sound, bounded calls), `uplink.rs` (mute), `server.rs`
(the bus object), `words.rs` (the sentences).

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

Laptop → device: `mars.call.press {key, what: "decline"|"hang_up"}` (never "answer"; a `can` of `answer` is ignored).

All five are in `mars.capabilities`.

## Held calls

Calls are kept in memory per (device, key). Dropped on `mars.call.ended`, by a `mars.call.active`
that doesn't list them, when the device's link ends (checked on every devices change) and when it
is forgotten. A call taken on the laptop does not depend on them (see "The call here"). Of all held, the ringing one shows, else the newest. A new `mars.call` replaces the device's call and clears `note`.

## The bus

The daemon owns `org.mars.Inbox.Phone` on the session bus, always (a laptop with no phone has
`Call` empty and `Chats` false, which core leaves out of accounts, bar count and recent chats),
at `/org/mars/Inbox`, interface `org.mars.Inbox1`.
- Properties: `State` "connected", `Unread` 0, `Chats` false, `Account` the name of the device
  whose call shows (empty without), `Call` an `a{sv}`. PropertiesChanged for `Call` and `Account`
  when the shown call changes.
- `Call`: `{id: key, state, name, line: number, since: s, video, phone: true, answer, here, muted,
  taking, decline, hang_up, note?}`; an empty dict without a call. `answer` is true when the call
  shown is ringing, is a cellular call (`mars.call` carries `cellular: true`, read in `call.rs`,
  default false: the app sets it only for the phone's default dialer, so a call of another app
  never offers Answer), the bluetooth crate says the phone is ready, no answer is under way
  (`taking`) and no call is here yet (so a second, waiting call never offers Answer; call waiting
  itself is not handled). The crate's readiness is bonded here, connected now (BlueZ `Connected`,
  any bearer: the phone is in range with Bluetooth on), hands-free gateway UUID listed, adapter
  powered; its changes (a watch) republish the call. There is no per-device switch for calls yet:
  a device that sends calls has them on. `here` is true only for the call that was answered here
  (by key; the key follows the phone's notification if it is replaced by another active one) and
  then shows the snapshot taken at the answer (active, `since` the answer time) instead of the
  phone's possibly older state; `muted` while its mic is muted. `decline` is true while ringing
  when `can` has `decline` or `hang_up`; `hang_up` while active when `can` has it, and always
  while `here`. `note` is a short sentence from `words.rs`, set after a failed press or answer,
  cleared by the next `mars.call` of that call.
- `Answer()`: fails at once with "The call is being answered here" while an answer is under way
  and with "Answer on your phone" when `answer` is false. `answer` is also false while the phone
  has an active call that isn't here. Otherwise the actor spawns the take (`hands_free::take`) and
  the method returns Ok as soon as the take has started (the core times commands out at 30 s, the
  take's worst case is about 54 s). The card follows `taking: true` ("Answering") and, whichever
  way the take ends, the republished dict carries `here` or the `note`. The take: mark the phone "call here";
  subscribe to Telephony's `InterfacesAdded` (calls are announced from their gateway's path, and
  the root object manager lists only gateways, so `lines::listed` asks the root, then each
  gateway, and fails if any listing fails); if no call and no gateway for the phone's address is
  listed, `ConnectProfile(0000111f)` in its own task (BlueZ's AlreadyConnected is "not ours";
  Pending counts as ours; a connect that outlives its 8 s is waited for 5 s more, then dropped);
  wait for the call by those signals. A matched call that is `waiting` fails at once with
  "Answer on your phone" and is never answered. Then, in `answer.rs`: the transport must exist
  and not be in `error`; `RejectSCO` is set false; `Activate()` runs before the answer (2 s) and
  the sound must show `pending` or `active` (2 s); if Activate says InvalidState or NotSupported
  (a sound link already exists, or the phone can't negotiate a codec), the call is still answered
  when the transport exists and isn't in `error`: that is the best hands-free allows, and the
  residual risk is a call answered while its sound stays on the phone; `RejectSCO` is read back
  false and the state re-read right before `Call1.Answer`. If Answer errors or times out, 1 s
  later the call's state is re-read: active goes on, gone is "ended before answered". Then wait
  3 s for the sound; `pending` extends the window to 6 s; if the state is still out of both,
  `Activate()` once and wait again. If the sound isn't `active` the caller is not dropped: the
  call stays on the phone, `here` stays false, the link is released and the note says "The call's
  sound stayed on the phone". Every D-Bus call and process is bounded (3 s). On failure the
  link the laptop made (or may have made) is dropped, the phone unmarked, and `note` and a desktop
  notice carry one of four sentences: "The phone couldn't be reached over
  Bluetooth", "The call's sound stayed on the phone", "The call ended before it was answered",
  "Answer on your phone". One answer at a time.
- A `Call1` is matched to the call by the phone's Bluetooth address (the gateway's `Address`)
  and state `incoming` or `waiting`. If the card's call has a number, only an incoming call whose
  `LineIdentification` ends like it matches; with no number, a call matches only when it is the
  one incoming call. Otherwise nothing is answered.
- `HangUp()`: refused with "The call is being answered here" while an answer is under way (the
  take is never cancelled by a hang up). For the call that is here, or when only the snapshot of
  it shows, `Call1.Hangup`; for any other call (a waiting one), "decline" while ringing,
  "hang_up" while active, as a press. A branch that can't act says so in a notice.
- `Mute(b)`: fails with "This call is not on this laptop" unless `here`. Runs in a task: `pw-dump`
  finds the `Audio/Sink` node whose `api.bluez5.address` (or name) is the phone's address and
  `wpctl set-mute` sets it, each bounded to 3 s. No PipeWire client library is in the workspace.
  A failure is logged and shown as a notice, and `muted` stays as it was. Which of the phone's
  nodes carries the uplink is the trial T8 to confirm.
- Events travel on one unbounded channel, so packets keep their order.

## The take and the call here

An answer under way (`Taking`) is cancelled, its link dropped and its caller told "The call ended
before it was answered", when the call's key leaves the held calls (`mars.call.ended`,
`mars.call.active`, the link ending, the device forgotten) AND PipeWire lists no call under the
phone's gateway (a lost link or notification alone never cancels it; the take itself fails when
PipeWire reports the call gone), and when the take task ends without reporting (a guard sends
`TakeLost`). A daemon stop aborts it too.

The actor keeps one `Here` (device, key, a snapshot of the call, the phone's address, the
Telephony gateway and call paths, `muted`, whether the laptop made the link, and a watcher task
(`over.rs`) that dies with it). The watcher ends the call when the `Call1` or its gateway is
removed (the cleanly listed call is missing), its `State` reads `disconnected` or
`org.pipewire.Telephony` changes owner; a failed listing or lost signal never ends it, the watch
is retried with a back-off. It also watches the transport's `State`: out of `active` and
`pending` for 3 s ends `here` without hanging up, with the note "The call's sound moved to the
phone", and the link is released, so the call goes back to the phone. Besides that, only the
device being forgotten and the daemon stopping end the call here. A Wi-Fi link drop or a lost
notification does not; the card then shows the snapshot, and Hang up still hangs up the
hands-free call. At a daemon stop a call here always gets `RejectSCO` true and
`DisconnectProfile(0000111f)`, even on a link the phone made, so no sound stays on the laptop
(the call goes on on the phone). Release runs in a task and each release or failed take's drop is
chained after the one before; a new take waits (6 s at most) for the last: `DisconnectProfile
(0000111f)` on the phone (only when the laptop made the link), then unmark. The unmark also
clears the phone from the gate's hushed list so a gateway left over is refused again. BlueZ
sends PipeWire `RequestDisconnection` for that call (the service whose remote UUID is `111f`),
which frees its RFCOMM link. A link the phone had up already is left to the gate, which hushes
an unmarked phone's gateway. The phone is never disconnected as a device, since it may be the
laptop's LE keyboard and mouse.

## A press that fails

Presses are tracked by (device, key, what) in `../presses.rs` (shared with notifications), 15 s each.
The card disables its buttons on a press and re-enables them when the Call dict changes, so each
failure sets `note` on the Call dict (PropertiesChanged) beside a desktop notice:
- `.pressed` with `needs: "open_here"` -> notice "Turn on Open notifications here on <device> to
  decline from this laptop", note "Turn on Open notifications here on the phone to decline from
  here".
- `needs: "unsupported"` (Android below 14, or a laptop without the marker) -> notice "<device>
  can't be declined from this laptop", note "The phone can't decline from the laptop".
- `done: false` with no `needs` -> notice "<device> couldn't press that", note "The phone didn't
  take the press".
- No `.pressed` in 15 s -> notice "<device> didn't answer", note "The phone didn't answer in time".
- The link is gone at the press -> "<device> isn't connected" (no note: nothing is waiting).

Contents are never logged.
