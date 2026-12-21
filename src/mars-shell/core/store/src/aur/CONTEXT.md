# AUR live data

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
- The Store clones into `$XDG_CACHE_HOME/mars/store/aur/<pkgbase>` as the user with
  `--depth 1 --no-checkout`, hooks off and HTTPS only. Clones are reused for 10 minutes.
  The plan reads `.SRCINFO` and the script sheet reads ordinary files directly from Git
  objects at the pinned commit. A dirty checkout or Git replacement ref in an older cache
  must never change what the user reviews.
- Build minutes (contract §4, PROPOSED): `$XDG_STATE_HOME/mars/store/aur-build-times`
  (`PACKAGE SECONDS` per line, last line wins) replaces the rule once the jobs slice writes it.
  `aur-installed` (one name per line, also the jobs slice's) keeps a package out of `first_aur`
  after its first install.

## AUR update checks

- Only `store.aur_updates` starts a check. Opening Installed and the scheduled
  `mars-store check` never send the list. Use valid package names present in the
  catalog's AUR index, explicitly installed, absent from the repo lists and outside
  pacman's ignored packages and groups. This checks names, so a locally built package
  sharing an AUR name also qualifies.
- Send those names to the AUR v5 info endpoint in batches of at most 100. Compare the
  returned versions locally with pacman's `vercmp`. Only strictly newer versions that
  mars-undo allows can be offered. With the VAUR filter on, send just those names to
  VAUR for the same version check as search. Neither service needs the installed versions.
- One check can run at a time. Stop starting batches after a minute. Each info request
  has a 10 s timeout and a 4 MiB limit. Count names absent from the AUR reply as
  `missing`, newer versions without a matching review as `hidden`. A request failure
  fails the check as a whole. A result can only lead to a separate `update_aur` plan
  (../plan/CONTEXT.md).

## VAUR filter

- The local catalog ranks a bounded set of candidates. A filtered search sends **package
  names** from those results to the AUR and VAUR v5 info endpoints after a 300 ms pause.
  A new query cancels the lookup. An AUR result needs the same name, package base and
  version in both replies and a nonempty reviewer in VAUR's `ReviewedBy`. This is a version
  match only. Repo results don't depend on either service.
- Planning an install or AUR update checks the versions again against the actual AUR builds,
  including dependencies and split packages. VAUR can give the same files a different
  commit id when it republishes them. Compare the **root Git tree** of the pinned AUR
  commit with the root tree advertised by VAUR for each package base. This covers patches,
  install scripts, modes and file names as well as the PKGBUILD.
- VAUR serves static Git data at `https://vaur.butterfly.so/BASE.git`. The Store reads
  `refs/heads/master` from `info/refs` and the corresponding loose commit object over
  HTTPS. It checks the object's size, type and Git id before reading its tree. Missing
  or ambiguous refs, a packed-only object or a timeout prevent a filtered plan. The
  whole VAUR check has a 30 second budget. No code from VAUR runs.
- This trusts the review service's account of its own work. The check covers the files
  committed to the AUR, leaving the contents of downloads and build outputs outside it.
  The original AUR commit stays pinned through the usual review and install flow.
