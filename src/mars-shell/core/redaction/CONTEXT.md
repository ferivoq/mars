# mars-redaction

Takes what names a person or their machine out of a text before they send it to someone.
The installer's report, About's "Report a Problem" and Drivers' report all go through
`Redaction::redact`, so a new pattern is added here once.

- `PrivateWords` are the names the caller knows, one set per kind. The crate reads nothing
  itself: gathering them is the caller's work. A caller that knows several spellings of a
  network (iwd's hex file name) gives each one.
- A name is hidden where it stands as a whole word, longest first, so `alice-laptop` is a
  `<host>` and not `<user>-laptop`; a login that is also a first name is `<user>`, so
  `/home/<user>` always reads the same. Case does not matter, except for a Wi-Fi name: networks
  are often called `Home` or `Guest`, and those are words in every path and message. In a script
  without spaces between words (Chinese, Japanese, Thai) a name ends wherever it ends.
- `Kept` is what must stay readable: `words` are never taken for a name (a computer called
  `mars`), and `joined` says whether a name inside `a_joined_word` belongs to the program's own
  vocabulary (the installer's step names).
- What has a shape needs no name: MAC addresses (also `dev_AA_BB…` and `wlxaabb…`), IPv4 and
  IPv6 addresses, e-mail addresses, UUIDs and machine ids, serial numbers after the word
  "serial", names under `/dev/disk/by-id/` and `by-label/` (systemd's `\x2d` spelling too), and
  whoever owns `/home/NAME`.
- The log also names people no list knows: a login typed wrong at a sign-in (`Invalid user bbo`,
  `user=`, `logname=`, `acct=`, `su (to `) is hidden by the word before it; `root` and numbers stay.
  Of a `sudo` line's `COMMAND=` only the program stays: its arguments can hold a password.
- E-mail addresses, then the other shapes, go before names: a name replaced inside one (`ed` in a
  MAC address) would hide its shape.
- PCI slots, versions, times and systemd units (`user@1000.service`) look alike and stay: a
  report without them helps nobody. `src/tests/identifiers.rs` holds the pairs.
- `cut` and `most_that_fit` shorten a report to a link's length.
