# The phone's calls and people

Topics and verbs: INTERFACE.md 3.24, "The phone's calls and people". The daemon side is
mars-link's `calls/server.rs` (methods, the `Phone` property) and `phone_book/`.

- The phone is the first daemon whose `Phone` property is a non-empty dict. The property stays
  while the phone is away (`linked` false, `sims` maybe empty), so the book and history stay too.
  Another service or device there drops what was held (people, calls, pictures asked) before
  anything is asked again. `default_sim` and `needs` (which may hold "phone_calls") pass through.
- Nothing is polled. The property's stamps say when to ask: `people` or `pictures` → PhoneBook,
  `calls` or `pictures` → RecentCalls (only while the messages window shows). A list has one
  read under way at a time (`ListReads`): its answer is shown even if the stamp moved
  meanwhile, and then one further read is asked, however often it moved. A failed read is asked
  again at the next change of any inbox service or when the messages window opens. An answer whose
  serial isn't the read under way (another phone, the window hidden) is dropped.
- The daemon matches numbers to people, nobody else on the laptop: a call row's `person`,
  `name` and `picture_path` are the daemon's, and `inbox.phone_number`'s `name` is NameFor's.
- Pictures: every row (people, searches, calls) shows the daemon's `picture_path` when it has
  one. For a call row or search result with a `picture` hash and no path, ContactPicture is asked
  once per (id, hash), only while the phone is `linked`. The picture landing moves the `pictures`
  stamp and the rows are read again; a moved stamp, or the phone linking again, forgets what was
  asked, so what is still missing is asked again (the daemon remembers refusals and drops asks
  past its limit). The full People list never asks: it would ask the phone for every picture.
- Core keeps the whole book, so the launcher can follow `inbox.phone_people` and searches are
  answered here. A number the dialer refuses (`phone_number::parse`) is left out of the book.
- A number is called with `inbox.call_number` (Dial). `inbox.call_start` is refused for a
  service without chats (the phone has no StartCall).
- Numbers: one parser, `mars_core_kit::util::phone_number` (`util/phone_number.rs`), shared with
  the launcher's typed-number row and Lens. A `tel:`/`callto:` link drops its parameters
  (`;…`, `?…`) and is percent-decoded; typed text is a number only with three or more digits, or
  seven or more once it has spaces, `-`, `.` or brackets, so "2-1" and "3.14" stay sums. `+`
  counts only first; `*`, `#` and the pauses `,` and `;` are kept (a `;` in a link only as `%3B`);
  letters make it no number. `tones_valid` is the
  daemon's set for `inbox.call_tones` (0-9, `*`, `#`, A-D; 1 to 32), checked before the call.
- Grouping in `inbox.calls` folds consecutive rows of one kind with the same `person`, or, when
  neither has one, the same digits. The row's `id` is the run's oldest call, so a call that joins
  the run leaves the row its id.
