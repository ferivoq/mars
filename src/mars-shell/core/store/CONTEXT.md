# mars-store

`mars-store serve` answers mars-core's `store` module over the child wire (contract:
`INTERFACE.md` §3.1w). `mars-store check` is the background half, run by
`mars-store-check.timer` (a few minutes after login, then every 12 hours) with no window and no
core.

## Driver catalog (`check`)

- `check` downloads the driver catalog (`../drivercat/CONTEXT.md`) when
  `$XDG_STATE_HOME/mars/store/drivers-v1.toml` is missing, over a day old or dated in the future
  (clock skew): a few KB, at most 1 MiB, checked by the lenient reader core uses before it
  replaces the copy (a `.part` file renamed over it, removed when that fails). Identical bytes
  are not rewritten, only re-stamped. A refused or failed download keeps the old copy, and so
  does one whose `serial` is below that copy's, or the same with other bytes (when the copy
  reads at all: a changed catalog always carries a new serial); offline is not a failure of the
  unit. The download goes through `mars_fetch::http::Http`, so tests
  hand it a fake.
- It is the only thing that downloads it: Settings > Drivers reads whichever copy is there and
  never starts a download.

## Update notification (`check`)

- `check` asks core for one notification, "A Mars update is ready" (`store.update_waiting`), when
  an update waits and 7 days have passed since both the last one (the time of
  `$XDG_STATE_HOME/mars/store/update-notice`) and the last system upgrade that completed
  (pacman's log). Nothing else says an update waits: there is no icon in the bar.
  An installed machine reads one fixed day of Arch, so its updates come when Mars ships, and a
  weekly limit keeps even frequent releases quiet. AUR packages are never counted.
- An urgent release doesn't wait for the 7 days: each one is told once as soon as a check sees
  it ("An important Mars update is ready"), then weekly like the rest. Its mark is the
  `mars-urgent=VERSION` that `mars-system` provides in the package list, the last release tagged
  urgent (`docs/RELEASES.md`). Later releases carry it on, so a machine that skipped the urgent
  one still hears of it. The file above holds the urgent release last told. Every check downloads
  the lists, as that is where the mark is.
- What waits is the Installed page's own list (`PackageDbs::updates`), so the page a click opens
  always shows it. Not pacman's `-Sup`: it fails when an update can't be worked out (an AUR
  package that needs an old library), which would keep the user from ever hearing of it, and it
  counts replacements, which the page doesn't list.
- Nothing is said while pacman runs (`db.lck`), looked at after the lists downloaded.
- A check that finds the system updated since the notification withdraws it
  (`store.update_done`) and forgets it.
- The timer is by the clock (`OnCalendar`): `OnUnitActiveSec` stands still while the machine
  sleeps, which on a laptop stretches 12 hours to days.
- A machine that never upgraded is told at once: its packages are as old as its ISO.
- Offline or with no core running, nothing is remembered and the next check tries again.

## Catalog data and live data

- The catalog (`~/.cache/mars/store/catalog-v1.mcat`) is built daily by a CI job from AppStream,
  the Arch package lists and the AUR. It says what an app *is*: names, text, pictures,
  categories, popularity. It is never the source for what is installed or which version is
  current: it lags the mirrors by up to a day.
- Live data (`Live`) is read from this machine: pacman's local and sync databases, the
  part-of-mars list and the running kernel's package. Every row's `state`, `version` and `to`,
  the app page's `installed`, `removable` and `part_of_mars`, the Installed page and the repo
  half of search's "Other packages" come from it.
- What any part of Mars reads of pacman the same way comes from `mars-pacman`: `vercmp`,
  `Relation` (`NAME[OP VERSION]`), `configured_repos`, the sync folder and db paths, and the
  sync db's archive (plain, gzip, zstd or xz, walked desc by desc with `for_each_desc`).
  A repo whose db is missing is left out quietly; one whose db does not read (damaged, empty, or
  compressed some other way) is left out with a warning, so one bad repo never hides the others.
  `pacman/sync_db.rs` keeps only what the Store takes from each desc and how it holds it.
- Pages publish only once both are there, so a button never shows Install and then flips to
  Open a moment later.
- Open launches a `.desktop` the installed package itself put in `usr/share/applications`
  (pacman's `local/NAME-VERSION/files`), one that is a shown Application: the catalog's desktop id
  when it is among them, else the first. The catalog's id is a guess made before install (a
  Flathub id, or the AUR repo's own file), and many `-bin` packages take theirs from the vendor's
  archive instead. A package that installed none (a command-line tool) has no Open button. The
  list is read on first ask and kept until the live data is read again.
- The catalog is refreshed (downloaded when stale) only after core's `catalog` call, which core
  sends while the Store window runs. A backend core keeps for Settings > Drivers alone (no
  window) plans and runs jobs from live data and never downloads the catalog.

## Extensions

- An extension is a package named `mars-ext-ID`: the rule is `mars_ext::util`'s, shared with
  core's ext module (ADR 0004). A curated `extensions.toml` entry makes one a catalog app, and
  then install, remove, its page and search treat it as any app.
- `store.extensions` and Installed also take extension packages from pacman's lists, so one
  Mars ships before the catalog has an entry for it (the catalog lags a day) still shows, as a
  `pkg:` row. Installed lists it even when it is a dependency and not foreign, which the rule for
  other packages would skip.
- It stays out of Today and the categories because its curated entry has no categories and no
  screenshots (a bare app): nothing here filters it out.
- A repo package's subtitle names the repo pacman would take it from (`available`, repos in
  pacman.conf's order): "Mars" for `[mars]`, else "Arch Linux".

## Watching pacman

- Each repo's list is the newer of pacman's own (`/var/lib/pacman/sync`) and the Store's copy
  (`plan/CONTEXT.md`), by the server's date both keep. Pacman's is only as new as the last
  `-Sy`, so without the copy a click on the update notification would open a page saying
  everything is up to date. One that doesn't read gives way to the other. `PrivateSync` rewrites `lists-changed` beside its lists once a
  refresh brought anything new, and an open Store reads again then.
- The live data is read again when `/var/lib/pacman/db.lck` is deleted, not on changes inside
  `local/`. pacman holds that lock for the whole transaction (and for `-Sy`), and removes it
  only after the local and sync databases are fully written. Watching `local/` would fire once
  per package folder, mid-transaction, while the database is half written.
- `MARS_STORE_PACMAN_DB` replaces `/var/lib/pacman` (pacman's `--dbpath`); the tests point it
  at an empty folder so a test's rows don't depend on what the machine has installed.

## Held packages

- A package pacman is told to ignore (`IgnorePkg`, `IgnoreGroup`, patterns included) is skipped
  the same way: Update all leaves it out, so counting it would keep the page from ever reaching
  "up to date". Its `undone` is null, and it has no Install Anyway: the user's own setting says
  no, and only they lift it. mars-undo writes its holds as `IgnorePkg` too, so a package in the
  held file goes by the held rule alone and an ended hold doesn't linger as an ignored package.
- After an undo, mars-undo lists the packages the undone update brought in
  `/var/lib/mars-boot/held` (`NAME<TAB>VERSION`, readable by everyone; `MARS_STORE_HELD` replaces
  it in tests). A package whose newest repo version is at or below its held version is not an
  update: `updates()` and `state()` leave it out, so the counts, the notification and Update all never
  include it. Installed shows it as skipped (the word people read; the code's is held): a held
  app is a row after the app updates carrying `held {undone, offered, installed}`, a held system
  package a line after the system updates (`held: true`), `held {apps, system}` counts both, and
  the summary names them after the updates ("· Firefox 146.0 is skipped", or "Firefox 146.0 is
  skipped. Everything else is up to date." with none). Every version about a hold is shown
  without epoch or pkgrel (`pacman::shown_version`), as people read it. Only packages a repo still offers are shown: the summary must agree
  with what Update all leaves out. The rule is the same `vercmp` one mars-undo applies, so
  the Store agrees with what pacman skips (IgnorePkg in `/etc/pacman.d/mars-undo-held.conf`)
  even before mars-undo has dropped an ended hold. Planning needs nothing of its own: pacman's
  `-Sup` skips the ignored names.
- Install Anyway (`store.plan {kind: install_anyway}`) installs the offered version, which may
  be below the undone one, so the row's menu and the question name `offered`. pacman resolves
  dependencies with ignored packages left out, without asking, so a held app that needs another
  held package (firefox needing a held icu) can't be planned as `-Sup -- firefox`: the planner
  first resolves `-Sp --needed -- PKG` with the holds lifted (a copy of `/etc/pacman.conf`
  without the `Include` of the held file, in the plan cache), names every held package in that
  list as a target too, then plans `-Sup --needed -- PKG HELD...` with the holds in place.
  pacman takes a named package even while IgnorePkg lists it (its question's default is yes, and
  `--noconfirm` takes it), so the plan shows what the job will do. The plan carries
  `ends_holds: true` and `held {version, also}` for the question; its job runs `store-helper
  update --anyway PKG HELD...`, which has mars-undo's `held-drop` end those holds once the
  upgrade has succeeded (job/CONTEXT.md).

## Part of Mars

- `$XDG_STATE_HOME/mars/store/part-of-mars` is written by `setup.sh` from `packages.txt`
  (`NAME` or `NAME optional` per line), so mars-store needs no path to the dotfiles repo.
- `/var/lib/mars-store/removed` is written by the root helper when the Store removes an
  optional Mars app; `setup.sh` and `apply.sh` skip those. A removed app is no longer shown as
  part of Mars.
- Removable = installed and (not listed, or listed `optional`).
- Restart needed (`restart_rule.rs`) is the contract's proposed list; the running kernel's
  package is read from `/usr/lib/modules/$(uname -r)/pkgbase`.

## AUR live data (`aur/`)

- The catalog's AUR facts are a day old and were linked by the builder, so an app page asks the
  AUR RPC (v5) when it opens: `search by=provides` on the stripped name, then one `info` for
  those names plus the app's package (search answers carry no `Provides`). Answers are kept in
  memory 10 minutes (failures 30 s, 64 packages at most); offline gives `live: failed` and the
  page keeps catalog data. The thread starts with the first app page.
- Re-check (contract Q12b): an AUR-linked app is installable only if the live `URL` normalizes
  (storecat's `normalized_homepage`, never a generic forge host) to the catalog homepage and
  `package_matches_app` holds, or a `[[link]]` or `[[app]]` in any of Mars's
  curated files (`$MARS_PREFIX/share/mars/store/curated/*.toml`) names the pair; a file that
  doesn't parse is skipped with a warning, the rest still count. Otherwise the page has `button: null`, no variants, and search
  lists the package under Other packages.
- Variants use storecat's `is_variant` (shared with the builder) plus the catalog's variant
  fixes; a `Joins` fix may name a repo package (an older major such as `fltk1.3`, labelled with
  the app's name and storecat's `version_suffix`: "FLUID 1.3"). Install picks repo > `-bin` > source build, never `-git`; an installed variant is shown
  instead of the pick.
- Clones: `$XDG_CACHE_HOME/mars/store/aur/<pkgbase>`, `git clone --depth 1` as the user with
  hooks off and https only, nothing in it is ever run. A clone younger than 10 minutes is
  reused, so the plan, `store.script` and the helper's `COMMIT` agree.
- Build minutes (contract §4, PROPOSED): `$XDG_STATE_HOME/mars/store/aur-build-times`
  (`PACKAGE SECONDS` per line, last line wins) replaces the rule once the jobs slice writes it.
  `aur-installed` (one name per line, also the jobs slice's) keeps a package out of `first_aur`
  after its first install.
