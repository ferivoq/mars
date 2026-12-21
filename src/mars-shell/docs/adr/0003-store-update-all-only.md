# The Store updates everything together, never one app

The Store offers only Update all: every repo package in one `pacman -Syu`, then AUR packages.
It has no per-app update.

Updating one app can bump a shared library to a new version and leave other apps unable to
start. pacman notices only when those apps declare the library version they need: on pacman
7.1, gimp declares `libcairo.so=2-64`, but krita and mpv declare nothing. Arch does not support
partial upgrades, and the Store must never leave Arch broken.

## Amendment (2026-12-21)

The rule still applies to every repo package. Update all upgrades them together.
It must never start AUR builds. An AUR update runs community build scripts, so it
needs a separate choice and a review of the pinned build files, including those
of dependencies. The Store offers each explicitly installed AUR package separately
and asks for confirmation even if the user has built it before. If a build needs
newer versions of installed repo packages, it requires a full repo update first.
