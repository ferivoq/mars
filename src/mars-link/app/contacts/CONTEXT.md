# Contacts and call history from the phone (`backends/mars/contacts/`)

The app answers `mars.contacts.ask` and `mars.call.history.ask` and pushes changes after them.
The packets' shapes are in the dialing contract; this file holds what the code can't show.

## Contacts

- One query on `CommonDataKinds.Phone` gives everything a row needs: the Data view carries the
  contact's columns, `CONTACT_LAST_UPDATED_TIMESTAMP` included, so contacts without a number never
  appear and no second query per contact is made. Numbers from several raw contacts of one person
  are folded by their digits.
- `full` when `since` is 0 or older than `DeletedContacts.DAYS_KEPT_MILLISECONDS` (30 days): past
  that, `DeletedContacts` has forgotten deletions, so an incremental page could miss them.
- `gone` holds the deleted contacts since `since`, and the contacts changed since then that no
  longer have a number (they drop out of the Phone query, so the laptop is told to drop them).
- `upto` is the newest timestamp read (updated or deleted), never the clock: a change committed
  between the query and "now" would be skipped otherwise. A book that doesn't change for 30 days
  therefore gets a full sync at the next link.
- `picture` hashes the JPEG that `mars.contacts.picture` would send: the stored thumbnail as is
  when it is already a JPEG of at most 96 px, else scaled and re-encoded. Hashes are kept by
  `PHOTO_ID` (it changes when the photo does), so a full sync reads each photo once per run.

## Call history

- `CallLog.Calls.LIMIT_PARAM_KEY` caps the query at the newest 500, newest first. Every answer
  and every push is the whole list with `full` on its first page, so calls deleted on the phone
  leave the laptop too, and the ask carries nothing. The call log has no deleted-rows table
  to send changes from.
- `sim` is `PHONE_ACCOUNT_ID`, the same id `mars.call.sims` uses.
- `ANSWERED_EXTERNALLY_TYPE` counts as `in`; unknown types are left out.

## Pushes and refusals

- A `ContentObserver` per kind is registered only while a laptop that asked is linked and the
  permission is granted, and dropped at `linkEnded`. Changes settle for 2 s before a push; a push
  with nothing new sends nothing, while an answer to an ask always sends at least one page.
- Pages go out in order and stop at the first one the core refuses; `LaptopFeed` then sends the
  whole answer again, and the contacts `since` the app keeps for that laptop only moves once the
  last page went out.
- Without `READ_CONTACTS` or `READ_CALL_LOG` the answer is one empty page with `needs`, and the
  phone shows an Allow notification once per permission, ever (`CallAccess.askOnce`, since every
  link brings the asks again and a refusal must hold; with `CallAsk.CONTACTS` or
  `CallAsk.CALL_LOG`, opening `AllowCallsActivity`), so a phone paired before the permission
  existed is asked too. The pairing chain asks for both as well. Either prompt answered calls
  `LaptopContacts.allowedChanged`: every linked laptop that asked gets its answer again and the
  observers are registered.
