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

Each of these steps is run by hand today. The plan is a job that runs them every night `main`
has changed, and publishes nothing when a test fails.
