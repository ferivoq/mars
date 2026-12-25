# Calls on the laptop (`backends/mars/call/`)

A ringing or active call shows on a laptop whose `mars.capabilities` answer lists `mars.call`
(`LaptopCalls.laptopAnswered`); packets: `../../daemon/src/calls/CONTEXT.md`. It rides the
notification listener (`NotificationsListener` hands each post and removal to `LaptopCalls` as
well) and follows the same "Notifications on the laptop" switch; no per-app switch.
- A call is a notification with template `Notification$CallStyle`, or category `call` with an
  `android.callType`. `NoteReader` returns nothing for it, so it never also travels as a note.
- `mars.call {key, state, name, number?, video, since?, can, status?, placed?}`: `name` is the title, else the
  `android.callPerson` name, else "Call"; `number` the person's `tel:` uri; `can` the `decline` /
  `hang_up` whose `android.declineIntent` / `hangUpIntent` really exist (no synthetic decline);
  never `answer` (the laptop answers over Bluetooth hands-free, pressing `answer` on the phone
  beside it). `since` is the moment the app saw the call turn active, kept for
  that key (the notification's `when` is not trusted). A secret notification (`VISIBILITY_SECRET`,
  notification or channel) sends name "Call" and no number. An unchanged repost sends nothing; a
  live removal sends `mars.call.ended {key}`.
- `hands_free: true` is sent when the notification's package is one whose calls the phone's
  call system knows (`PhoneCallApps`): the default dialer, a system call screen, or an app that
  holds `MANAGE_OWN_CALLS` (WhatsApp and the like place their calls through Telecom, which hands
  them to the Bluetooth call service like a cellular one; seen in `dumpsys telecom` on a Galaxy
  S26, 2026-12-21). Hands-free carries only those calls, so the laptop offers Answer only for
  them. The set is read at the first call after none was live, so an app installed since counts.
- Snapshots: a link opening, a link replaced and a send the link refused (5 s later) send
  `mars.call` for each current call, then `mars.call.active {keys}` (every live call key, possibly
  empty). The listener unbound, access taken away or the switch turned off sends
  `mars.call.active {keys: []}`. A laptop's feed (worker, linked set, resend after a refused
  send) is `LaptopFeed`, shared with `LaptopNotifications`; the listener stays bound while a
  laptop takes either.
- `calling`: a call of the phone's own dialer whose notification shows no running chronometer
  (`EXTRA_SHOW_CHRONOMETER`) is an outgoing call not yet connected (`CallRules.calling`). It
  turns `active` when the chronometer shows, when a notification that had no start time (`when` 0)
  gets one (Samsung shows no chronometer, but sets `when` as the call is picked up:
  `CallRules.connected`; a `when` there from the start says nothing), 90 s after it was first seen calling (a vendor whose
  notification never shows one), or at once when that key was already seen ringing or active, so
  an answered incoming call never goes back to calling (`CallRules.settled`). What was seen
  connected is kept per key until its notification goes (not when the laptops leave), so a held
  call isn't shown calling again after a reconnect; it is dropped only when the listener unbinds,
  as removals can't be seen then. `since` starts with `active`; `status` is sent whatever the
  state, and the laptop shows it for active calls only. Whether a dialer shows the chronometer only once connected is the
  vendor's choice; the laptop's hands-free line is exact and wins there.
- The state is not only the notification's `callType`: Samsung's one in-call notification says
  `callType` 2 also while a call-waiting call rings, with only a "Hang up" intent. `callType` 1
  and 3 ring; for 2 (and with no `callType`) the `AudioManager` mode decides (`CallRules.state`):
  ringtone is `ringing`, in-call or in-communication `active`, and normal `ringing` only while the
  notification has no start time (`when` 0: Samsung's ringing call; a ring silenced by Do Not
  Disturb or the ringer switch never sets the ringtone mode, 2026-12-22), else `active`. Call waiting keeps the mode at
  in-call while the second call rings, which is why an explicit 1 or 3 wins. The mode needs no
  permission. From Android 12 a mode listener is registered before the first read and stays while
  a call is sent; a changed state sends the call again. On Android 11 the mode is read when the
  notification updates.
- `mars.call.press {key, what}` on a call of the phone's own dialer (`PhoneCallApps.dialers`:
  the default dialer and the system call screens) answers it (`answer`: `CallAccess.answer`,
  `TelecomManager.acceptRingingCall`) or ends it (`CallAccess.endCall`, `TelecomManager.endCall`)
  through Telecom (`ANSWER_PHONE_CALLS`, `CallAccess.mayPress`). An answer also reaches a ring Do Not
  Disturb silenced, which Android hides from hands-free. Never
  through the notification: Samsung's in-call notification carries a `hangUpIntent` that is its
  content intent (it opens the in-call screen and ends nothing; `dumpsys notification` on a
  Galaxy S26, 2026-12-22). `endCall` ends Telecom's foreground call or rejects the one ringing,
  so an `answer` or `decline` while the audio mode says a call is under way (call waiting) is
  refused with `needs: "unsupported"` rather than holding or ending the call in progress. Without the grant the answer
  is `done: false, needs: "phone_calls"`, and the phone shows an Allow notification that opens
  `AllowCallsActivity` (the system prompt, or the app's settings once it was refused for good);
  pairing asks for it after the microphone, together with `CALL_PHONE` and
  `READ_PHONE_STATE` (`CallAsk.PHONE_CALLS`, one Phone group, one prompt) and the contacts and
  call log permissions the phone book uses (`CallAsk.CONTACTS`, `CallAsk.CALL_LOG`). Each action
  checks only what it uses, and the Allow notification asks for the whole group. The laptop
  offers no calling at all until a SIM list arrives, so sending SIMs without the grant also asks,
  once ever (`CallAccess.askOnce`). Telecom ignores this for calls other apps manage
  themselves, which is why those keep their buttons; an `answer` on one of those is refused with
  `needs: "unsupported"`, hands-free alone answering those.
- On any other app's call the live notification's intent for `what` is sent through
  `LaptopNotifications.fire`, which allows a background start from Android 14. `decline` falls
  back to the hang-up intent and `hang_up` to the decline intent, whichever exists. An intent
  equal to the notification's content intent only opens the app, so it is answered
  `done: false, needs: "unsupported"`. These are
  activities and need what notes' screens need (`LaptopNotifications.opensHere`: the laptop's
  marker, the per-laptop **Open notifications here** switch, the companion association,
  Android 14). Missing, the answer is `mars.call.pressed {key, what, done: false, needs}` with
  `open_here` when the device and laptop support it (Android 14 and the laptop lists
  `mars.marker.show`) and `unsupported` otherwise. Otherwise `done: true`, or `false` without
  `needs` when the notification, intent or send is gone. The notes' locked-or-asleep gate does
  not apply: the in-call screen shows over the lock screen.
## Placing a call

- `mars.call.place {key, number, sim?}`: `key` (at most 64 characters) is the laptop's, `number`
  only `0-9 + * # , ;` and at most 80 (`CallRules.placeable`; anything else is `done: false`).
  `TelecomManager.placeCall(tel:NUMBER)` is a binder call into Telecom: no activity and no
  background-start rule, so it works with the app in the background. It always carries
  `EXTRA_PHONE_ACCOUNT_HANDLE`, or a phone set to ask each time pops its own SIM chooser.
  Emergency numbers open the phone's dialer to confirm; never test with one.
- The SIM is `CallSims.chosen`: the asked `sim` id, else the phone's default for calls, else the
  first. An asked id the phone doesn't have, or no phone account at all (a tablet), answers
  `needs: "choose_sim"`. With the "Notifications on the laptop" switch off the answer is
  `needs: "calls_off"`. Without `CALL_PHONE` and `READ_PHONE_STATE` (`CallAccess.mayPlace`; the
  SIM is chosen from the phone accounts) it is `needs: "phone_calls"` and the Allow notification
  shows, as for presses.
- The answer is `mars.call.placed {key, done, needs?}`. A placed call's dialer notification
  carries `placed: KEY` from the first post on (`CallPlaces`): the oldest place of the last 60 s
  whose number matches the notification's (`CallRules.sameNumber`, the daemon's rule: the dialed
  part before `,` or `;`, a trunk 0 dropped when 7 digits stay, the last digits up to 10 when both have at least 7,
  else all), never a call first seen ringing, even once it turns active. A call
  that shows no number (hidden on the lock screen, or a contact link) takes the key when exactly
  one place waits and the call was first seen after it. A place no call
  joined is let go after 60 s (longer than the daemon's 45 s placeholder), checked on every use.
- `mars.call.press {key: PLACE_KEY, what: "hang_up"}` on a place still held ends the placed call
  through Telecom's `endCall` (a place is made synchronously on the feed's worker, so there is no
  place still to drop). A place key no longer held ends nothing: it is looked up as a call key and
  answers `done: false`, since `endCall` would end whatever call is in front. Any other press on
  a place key is `done: false`.

## SIMs

- `mars.call.sims {sims: [{id, label}], default?, needs?}` goes to a laptop when its link opens
  or is replaced, and to all when the phone's subscriptions change
  (`SubscriptionManager.OnSubscriptionsChangedListener`, registered while a laptop takes
  `mars.call`; `SimWatch` creates, adds and removes it on the main thread, in that order, because
  before Android 12 its constructor takes the calling thread's looper; it reports on the feed's
  worker). `id` is the
  `PhoneAccountHandle` id, `label` the phone account's label (the carrier or SIM name), else
  "SIM N". No `default` means the phone asks each time. An empty list means the phone can't place
  calls. Without `READ_PHONE_STATE` the list is empty; `needs: "phone_calls"` comes with it
  while any of the Phone group is missing. Once the prompt is answered (`AllowCallsActivity` or pairing, `LaptopCalls.allowedChanged`) the list is
  sent again.
- SIMs are sent whatever the "Notifications on the laptop" switch says: placing needs no
  notification access.

- Pure logic: `CallRules`, `CallSims` and `CallPlaces`, tested in `CallRulesTest`,
  `CallSimsTest` and `CallPlacesTest`.

