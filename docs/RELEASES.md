# Branches, versions and releases

## Branches

| Branch | What it is |
|---|---|
| `dev` | Daily work. Commits and pull requests go here. Nothing on it reaches users. |
| `main` | What users get: packages, the ISO and the website are made from it. |

`main` only ever moves forward to a commit of `dev`, when the maintainer decides to ship:

```sh
git push origin dev:main      # refused unless main can move straight forward to dev
git fetch origin main:main    # brings the local main along
```

Neither command changes the files of the checkout, so `~/stow` stays on `dev`. Moving `main`
also deploys the website when `www/packages/` changed (`.github/workflows/website.yml`).

**An urgent fix** that can't wait for the rest of `dev` is made in a worktree of `main`, pushed to
`main`, and then `main` is merged into `dev`. Until that merge, `dev` can't be shipped.

Other branches are short-lived: merged into `dev` or deleted within days.

## Versions

- **The build** is the day it was made: `2026.12.16`, and `2026.12.16.1` for a second one that
  day. Every package built from this repository has that version, and the commit of `main` it
  was built from is tagged `v2026.12.16`. pacman compares this one, so it only goes up.
- **The name**, such as Mars 1.0 Beta, is in `root/etc/os-release`. The maintainer changes it by
  hand on `dev` when there is something to announce, and that version gets a GitHub release with
  notes. Builds don't change it.

## From main to users

The recipes and release tools are in
[mars-packages](https://github.com/marsian83/mars-packages), which pins the commit of `main` and
the version. The packages are built once, published to `[mars-testing]`, tested there, and the
same files are then published to `[mars]`, which every machine updates from. `[mars-testing]` is
a step of the release, not a channel people choose. The ISO is built from the packages in
`[mars]` (`src/mars-iso/CONTEXT.md`).

A release's packages, its ISO and its tag all name one commit, in this order:

1. Move `main`, then tag that commit and push the tag:
   `git tag -a v2026.12.16 -m 2026.12.16 main && git push origin v2026.12.16`. A pushed tag is never moved.
2. In mars-packages: `tools/bump v2026.12.16 2026.12.16`, build, `[mars-testing]`, `[mars]`.
3. Build the ISO from a bundle of `main` and the tag. The build stops when the tag is missing or
   `[mars]` serves another release's packages.
4. `tools/upload-iso` publishes the ISO, its checksum and its `build.txt` (the release, the
   commit, and every package with its version), after checking them against the tag on GitHub
   and `[mars]`.

Each of these steps is run by hand today. The plan is a job that runs them every night `main`
has changed, and publishes nothing when a test fails.
