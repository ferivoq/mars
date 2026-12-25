# mars-hw

The hardware fixes: changes only some machines need, one `mars-hw-ID` package each, installed
only where the fix's match fits (docs/adr/0003). Words: GLOSSARY.md.

## Layout

- `fixes/ID.toml`: one fix. `name`, `part` and `summary` (what Settings > Drivers shows for an
  installed fix: the part's everyday name in a few words, then one short sentence on what works
  because of it, for someone who knows no module names; no model name, `’` for an apostrophe),
  `why` (what breaks without it, in a few sentences), `links`
  (the upstream bug, driver or wiki page), `packages` (Arch packages it needs: the package's
  depends), `until_kernel` (the kernel that made it unneeded), `after_install` (a program under
  the prefix and its arguments, run after install, upgrade and every checkout apply, never in a
  chroot), `[[when]]` and `[[unless]]`. One fix is one thing that ends at one time: two problems
  of one model that a BIOS or kernel could fix apart are two fixes (`hp-zbook-ultra-g3a-panel`,
  `-resume`).
- `files/ID/`: the fix's files as installed under `/usr` (`lib/modprobe.d/mars-hw-ID.conf`,
  `lib/udev/rules.d`, `lib/udev/hwdb.d`, `lib/systemd/system`, `lib/mars/root`, `share/libinput`,
  `share/uwsm/env-hyprland.d`). Kernel parameters: `lib/mars/hw/cmdline.d/ID.conf`, plain words
  (`#` lines are comments). A machine the installer set up boots a unified image that carries its
  own command line: `make install` links the file as `/etc/cmdline.d/mars-hw-ID.conf`, which
  mkinitcpio adds to `/etc/kernel/cmdline` (the installer's boot image check expects the planned
  line, then exactly the words of each `/etc/cmdline.d/mars-hw-ID.conf`'s fix file; any other
  `.conf` there fails it). A GRUB machine gets them through root/etc/default/grub.d/mars.cfg. One
  file per fix, `ID.conf`: only that one is linked. Its units are enabled
  by its own `lib/systemd/system-preset/80-mars-hw-ID.preset`, never by mars-system's preset.
  `make install` adds the marker `lib/mars/hw/fixes/ID`.
- `held/`: fixes drafted but not shipped, each with why (below). The matcher doesn't read it.
- `apply`: the same on a checkout, run by root/apply.sh (`check`, `apply`); ledgers in
  `/var/lib/mars/hw-{files,fixes,packages}`: a fix enters `hw-fixes` once `hw installed` ran for
  it, a package leaves `hw-packages` once pacman removed it, so a failed run is redone (check reports a fix not yet in `hw-fixes`); a failing
  `after_install` doesn't hold it back, as it runs on every apply anyway. It makes the
  `/etc/cmdline.d` links too, for an installer-made machine run from a checkout, but never as the
  only command line there: without `/etc/kernel/cmdline` or another file with a `root=`, mkinitcpio
  would build a unified image that can't find its disk. A machine with such an image gets no fix
  that has a kernel option, and a line saying why; any other gets the fix without the link. Its
  packages are installed explicitly (no `mars-hw-ID` package depends on them on a checkout) and
  removed only when no package needs them. A checkout never installs Mars's own packages (`mars-*`):
  a fix that needs one not installed is left out whole, with a line saying so. It gets no marker, as
  a marker means the fix is in place (Settings > Drivers lists them). It prints `initcpio` / `grub` for root/apply.sh,
  which makes the boot image and menu once for everything.
- `Makefile`: `install ID=`, `install-table` (run by tools/install's system side, so mars-system
  carries every fix's toml in `/usr/share/mars/hw`), `ids`, `check`.

## Matching

`root/etc/mars/hw` (installed as `/usr/lib/mars/root/hw`) is the only reader of the toml files:
`matches`, `packages` (their mars-hw-ID), `store` (every fix's, for the ISO),
`deps ID`, `plan` (install / remove lines against pacman's database; a fix any of whose `[[when]]`
has `usb` is never removed by it, only ended by `until_kernel`: the device may just be unplugged), `why ID`; as root,
`installed`, `upgraded` and `removing` (IDs, or pacman's target paths on stdin; `removing`
disables the units the fix's preset names, and needs no toml). `--fixes DIR` and
`--sysroot DIR` for tests and the checkout. A fix file that doesn't read fails the whole run.

A fix fits when any `[[when]]` fits, no `[[unless]]` does, and the oldest installed kernel
(`/usr/lib/modules/*/vmlinuz`) is older than `until_kernel`. Every key of one table must fit:

| key | fits when |
|---|---|
| `driver = "NAME"` | a device is bound to that driver (`/sys/bus/*/drivers/NAME/<device>`) |
| `module = "NAME"` | the module is loaded |
| `pci = ["VVVV:DDDD", "VVVV:*", "VVVV:LOW-HIGH"]` | a PCI device has one of those ids |
| `[when.pci_driver]` `ids = [...]`, `drivers = ["", "NAME"]` | one PCI device has one of the ids and one of the drivers (`""`: none) |
| `usb = ["VVVV:PPPP"]` | a USB device has one of those ids |
| `dmi = { FIELD = ["glob"] }` | each field given fits one of its globs, case ignored (`sys_vendor`, `product_name`, `product_family`, `product_sku`, `product_version`, `board_vendor`, `board_name`, `bios_version`) |
| `cpu = { vendor = "intel", family = 6, models = [170] }` | the first processor |
| `laptop = true` | a laptop chassis type, or a system battery (a mouse's, `scope=Device`, doesn't count) |
| `display_chips = 2` | at least that many graphics chips (PCI class 0x03) |

A fix whose driver replaces the kernel's lists its own driver among `drivers` too, so the fix
still fits once it works (broadcom-wl).

## Drivers Mars packages

A driver the kernel doesn't have yet, or has in a version that doesn't work on a model, is a DKMS
package in mars-packages that the fix lists in `packages`, one per driver:

- `mars-camera-dkms` (`galaxybook5-camera`): src/mars-camera/kernel, at a pinned commit.

Its `dkms.conf` names the kernels it is for, in `BUILD_EXCLUSIVE_KERNEL`: pacman's DKMS hook reads
that key only, and warns at each update about a kernel left out by the `_MIN` and `_MAX` ones. On
any other kernel DKMS skips it and the kernel's own drivers load, so a kernel too new for it never
fails an update, but the fix is then on the machine and does nothing. The build runs in pacman's
hook: one that fails leaves that kernel without the driver and the update finished. The module is
unsigned. It loads with Secure Boot on because linux and linux-zen don't enforce module signatures
(`CONFIG_MODULE_SIG_FORCE` is off, and no lockdown is set), not because a key vouches for it; a kernel
started with `lockdown=integrity`, as the ISO's is, refuses it.

Before Mars moves to a new kernel series, for each of them:

- 7.4: `mars-camera-dkms` is for 7.3 only. Until it covers 7.4, the 940XHA's camera is grainy and
  upside down there.

## Who reads the matches

- The installer's hardware probe (`src/mars-installer/engine/src/hardware/machine_needs.rs`)
  runs `hw packages` on the live system and installs them from the ISO's package store, what they
  need as dependencies (named to pacman, it would stay when the Store removes the fix), in a
  chroot: `91-mars-hw-boot-image.hook` and `92-mars-hw-boot-menu.hook` are masked there (it makes
  the boot image and menu itself); `93-mars-hw-installed.hook` runs (presets work offline).
- `src/mars-iso/build-root` puts `hw store` in the package store.
- root/apply.sh runs `apply` on a checkout.
- mars-system's pacman hooks (`root/etc/pacman.d/hooks/9[123]-mars-hw-*.hook`): the boot image
  for a fix's module option or kernel parameter, the boot menu for a kernel parameter (only where
  `/boot/grub/grub.cfg` is), `hw installed` / `hw upgraded` for the markers a transaction brought,
  and `hw removing` before a fix package goes.
- The recipe is `packages/mars-hw/PKGBUILD` in mars-packages: one `package_mars-hw-ID` per fix
  calling `_fix`, its `depends+=()` written out so .SRCINFO has them; check() fails when
  pkgname and `make ids` differ, or a package's depends and `hw deps ID`.
- The Store's update (root/etc/mars/store-helper, `hardware_fixes`), on a system installed from
  packages: after the upgrade, `hw plan`'s `mars-hw-ID` lines installed and removed; a failure
  there is logged and redone by the next update.

## Held

- `hda-power-save`: snd_hda_intel is on nearly every machine, so this is a power policy, not a
  hardware fix: it belongs with mars-core's power mode (AC / battery), for HDA and SOF alike.

## Dropped

- `intel-hybrid-cpu` (intel-lpmd + thermald): measured on a Lunar Lake laptop on battery, lpmd
  saved nothing (idle and light load within run-to-run drift) and slowed launches by ~5 ms; it
  never changed Mars's EPP. Both depend on upower, which pulls in libimobiledevice and its
  libraries (~7 MB) and one more resident daemon. thermald was not measured: firmware DPTF
  already holds the limits it would.

## Adding a fix

Only a fix a distribution already ships to its users, with the reason written in `why`, and
an upstream link wherever one exists. Write our own files from the facts (ids, parameters):
nothing in the repo names another distribution. Prefer a module option (modprobe.d) to a kernel
parameter where the driver is a module. Then: `fixes/ID.toml`, `files/ID/`, a
`package_mars-hw-ID` in the PKGBUILD, a case in `tests/root-helpers/test_hw.py` that the match
fits the hardware it is for and not a near miss.
