# phone_book

The daemon's copy of each device's contacts and call history, so the laptop can show
recent calls, find a person to call and name a number without asking the device each time.
The app's side is its `backends/mars/contacts/`. SIMs (`mars.call.sims`) are kept by `calls/`
(`place.rs`), not here.

## Packets

| Packet | Way | What the store does |
| --- | --- | --- |
| `mars.contacts.ask {since}` | to the device | Sent when a link opens (capabilities), with `people_upto_ms` (0 = everything). |
| `mars.contacts {full, upto, people, gone, more, needs?}` | from it | `full` starts a new book, built aside and swapped in when `more` is false; other pages replace people by id and `gone` removes; `upto` is kept once `more` is false. |
| `mars.contacts.picture.ask {id, picture}` | to it | One at a time per device, only while linked; an ask unanswered after 15 s is put back once, then dropped. |
| `mars.contacts.picture {id, picture, jpeg?}` | from it | Taken only for a hash asked for (or waiting) that a person still uses; base64 over 64 KiB is refused undecoded; a JPEG whose SHA-256 (first 8 bytes, `hash.rs`) matches `picture` is written; no `jpeg` settles the ask. |
| `mars.call.history.ask {}` | to it | Sent when a link opens; the answer is the whole history. |
| `mars.call.history {full, calls, more, needs?}` | from it | Rows merge by id, newest first, at most 500; a `full` history is built aside and swapped in when `more` is false. |

A page with `needs` ("contacts", "call_log") keeps that need and changes nothing else; the
next real page clears it. Ids may come as numbers or strings and are kept as strings. People
with no phone number and calls of an unknown kind are left out; text loses control characters
and is clipped (`crate::text::clipped`, shared with `calls/call.rs`).

A full sync's pages change nothing anyone reads until its last page, so the people (or calls)
stamp moves once per finished sync; incremental pages move it per page. A link that starts
again drops a full sync left half done.

## On disk

In the state folder, written by one writer task (`saver.rs`) through `spawn_blocking`, so a
large book never stalls the daemon's thread:

- `phone-book/DEVICE.json`: the `DeviceBook` (people, calls, `seen_at_ms`, needs, the
  two `upto` marks, the name and `linked_at_ms`, when its link last started, which picks the
  book shown).
- `phone-pictures/DEVICE/HASH.jpg`: contact pictures. After a contacts sync ends (`more`
  false) the folder is swept of pictures no person uses.

Saves are queued by name, and the writer reads the store when it writes, so a burst of pages
becomes one write and a book or picture of a device already forgotten is never written.
Forget (`devices.on_forget`) drops the device from memory first, then queues the removal of
both paths. Every `devices_changed` drops the books of devices no longer paired the same way,
and the first one after start also queues `Save::Prune`, which deletes any book file or picture
folder on disk whose key is not paired.

## Which device

Every read names its device. The D-Bus layer (`calls/book_reads.rs`, `calls/server.rs`) reads
`shown()`: the device with a book that is linked, else whose link started last (`linked_at_ms`),
so the book and history stay while the phone is away. SIMs from `calls/` only add what is needed
to place a call. A call placed from the laptop is named with `name_for`.

## The API for the D-Bus layer

`PhoneBook` (cloneable, `mod.rs`):

| Call | Gives |
| --- | --- |
| `shown()` | The device whose book the laptop shows (see above). |
| `recent_calls(device, limit)` | `RecentCall` rows, newest first. `name`, `person` and `picture` come from the book, matched with `crate::phone_numbers::same_number` (`numbers.rs` indexes the last 7 digits of each number's dialed part); else the row's own name. `sim` is the raw SIM id; the caller turns it into a label from `calls/`'s SIMs. |
| `people(device)` | `Person` rows by name, with numbers, `starred` and the picture's hash. |
| `picture_path(device, hash)` | The JPEG's path when it is on disk; checked outside the books lock. |
| `picture(device, id)` | The path if on disk, else `None`, and the picture is asked for while the device is linked. |
| `caller_picture(device, number, name)` | The path of a caller's picture if on disk: the person by number, or, for a call without one, the only person of that name. `want_caller_picture` asks for it. |
| `state(device)` | `BookState`: name, linked, missed, needs and the change `Stamps` (calls, people, pictures); `None` with no book. |
| `calls_seen(device)` | Stores `seen_at_ms` = now (or the newest call, if later). |
| `name_for(device, number)` | For the call card of a placed call and `NameFor`. |
| `changes()` | A `watch` that moves on anything that may change a state or a read. |

Stamps start at the daemon's start time in milliseconds and count up, so a restart never
repeats a stamp core has seen. The pictures stamp moves only after a picture is on disk, once
for the pictures of a second (`PICTURES_TOLD_TOGETHER`, as they arrive one by one), so a
read that follows it finds the file.

`missed` counts missed calls after `seen_at_ms`. The first finished history sets it to the
newest call, so a phone's old missed calls don't count as new.
