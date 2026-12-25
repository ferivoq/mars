# qml/panels/callask

The ask for a `tel:` or `callto:` link: a web page's number, a chat's, or a phone number Lens
found (its find's `uri` is `tel:+DIGITS`). `com.marslinux.phone.desktop` (hidden from the
launcher) handles both schemes with `mars-shell open call-ask %u`, which core passes on as
`ui.open {panel: "call-ask", args: [link]}` and `Main.qml` hands to the `call-ask` slot's
`open(args)`, as the calendar's `webcal:` handler does. It is a `Sheet`: a link comes from any
app, with no bar icon to hang from.

- Any page can open a `tel:` link, so a link never calls by itself: only a press on Call does.
  Enter does nothing until the keyboard is on a button (Tab); Escape, a press outside and Cancel
  close it.
- On opening it reads `inbox.phone_number {text: link}` (core's one parser, shared with the
  launcher): the question is "Call SHOWN?", with the person's name under it when core matched
  one. A reply for an older link is dropped. A link core can't read says so, with only Close.
- `inbox.phone` (only while open) gives "On DEVICE". Without a phone that is `on` it says why
  (none linked; DEVICE isn't linked right now, since `inbox.phone` names the book's phone while
  it is away; Phone calls not allowed for Mars Link, `needs` holding `phone_calls`; no SIM) and
  offers only Close.
- With two or more SIMs, a SIM button opens a Menu of them, ticking the pick or else the phone's
  `default_sim` (core's, never a guess here); the pick goes with the call as `sim` and is dropped
  when the SIM list no longer has it. With one SIM nothing is sent and the phone uses it.
- Call goes through `inbox/call/CallDialer` (`inbox.call_number {number, sim?}`, one at a time).
  It waits in place (a spinner after the pending delay) and closes on success: the call card
  takes over. A refusal is said under the buttons, except `unavailable` while the phone isn't
  `on`, which the line above already says.
- A second link while the ask is up replaces the first (`Sheet.openedAgain`): the number is read
  again, the SIM pick and any refusal cleared and a dial under way let go (`CallDialer.reset`; its
  late reply changes nothing), so Call always dials the newest link.
