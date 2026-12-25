import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

import support
from test_hw import Machine

CAMERA = "galaxybook5-camera"
MARKER = f"/usr/lib/mars/hw/fixes/{CAMERA}"
LEDGER = "/var/lib/mars/hw-fixes"
PACKAGES = ("mars-camera-dkms", "mars-camera-intel")

PACMAN = """#!/bin/sh
echo "$*" >>/run/pacman.log
if [ "$1" = -S ]; then
  for name; do case $name in -*) ;; *) echo "$name" >>/run/installed ;; esac; done
fi
[ "$1" = -Q ] || exit 0
grep -qx "$2" /run/installed
"""

INSIDE = """set -e
mount --bind "$1/sys" /sys
mount -t tmpfs tmpfs "$2/layer"
mkdir -p "$2/layer/usr/bin" "$2/layer/usr/lib/mars" "$2/layer/work"
install -m755 "$2/pacman" "$2/layer/usr/bin/pacman"
mount -t overlay overlay -o "lowerdir=/usr,upperdir=$2/layer/usr,workdir=$2/layer/work,userxattr" /usr
mount -t tmpfs tmpfs /usr/lib/mars
mount -t tmpfs tmpfs /var/lib
mount -t tmpfs tmpfs /etc
echo root:x:0:0::/root:/usr/bin/bash >/etc/passwd
echo root:x:0: >/etc/group
mount --bind "$2/run" /run
exec /usr/bin/bash "$3"
"""


USB_FIX = """name = "A USB fix"
part = "USB"
summary = "It has a driver of Mars's own."
why = "Because."
packages = ["mars-usb-dkms"]

[[when]]
usb = ["1234:5678"]
"""

OPTION = "asus-fa506ncg-backlight"
OPTION_FIX = f"""
state() {{
  [ -L /etc/cmdline.d/mars-hw-{OPTION}.conf ] && echo link || echo nolink
  [ -e /usr/lib/mars/hw/cmdline.d/{OPTION}.conf ] && echo file || echo nofile
  [ -e /usr/lib/mars/hw/fixes/{OPTION} ] && echo marker || echo nomarker
  grep -qsx {OPTION} "$ledger" && echo listed || echo unlisted
}}
"""
UNIFIED = """
mkdir /etc/mkinitcpio.d
printf '%s\\n' "PRESETS=('default')" 'default_uki="/efi/EFI/mars/mars.efi"' >/etc/mkinitcpio.d/linux-zen.preset
"""


class Apply(unittest.TestCase):
    """The real script as root of a throwaway namespace: its /sys, /usr, /var/lib and /run are the test's."""

    def setUp(self):
        works = subprocess.run(["unshare", "-rm", "true"], capture_output=True, timeout=10)
        if works.returncode != 0:
            self.skipTest("unshare -rm fails here: no throwaway namespace to run it in")
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.machine = Machine(Path(tmp.name) / "machine")
        self.machine.dmi(sys_vendor="SAMSUNG ELECTRONICS CO., LTD.", product_name="940XHA")
        self.machine.module("snd_hda_scodec_max98390")
        self.outside = Path(tmp.name) / "outside"
        for d in ("layer", "run"):
            (self.outside / d).mkdir(parents=True)
        (self.outside / "pacman").write_text(PACMAN)
        self.repo = Path(tmp.name) / "repo"
        shutil.copytree(support.REPO / "src/mars-hw", self.repo / "src/mars-hw")
        shutil.copytree(support.HELPERS, self.repo / "root/etc/mars")

    def run_apply(self, script: str, installed=()):
        (self.outside / "run/installed").write_text("".join(f"{p}\n" for p in installed))
        steps = self.outside / "steps"
        steps.write_text(f"apply={self.repo}/src/mars-hw/apply\nmarker={MARKER}\nledger={LEDGER}\n{script}")
        out = subprocess.run(["unshare", "-rm", "bash", "-c", INSIDE, "-", str(self.machine.root),
                              str(self.outside), str(steps)], capture_output=True, text=True, timeout=60)
        return out

    def test_a_fix_whose_mars_packages_are_not_here_is_left_out_whole(self):
        out = self.run_apply("""
bash "$apply" check
bash "$apply" apply || exit 9
[ ! -e "$marker" ] || echo MARKER
! grep -qx galaxybook5-camera "$ledger" || echo LEDGER
""")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout, "")
        self.assertEqual(out.stderr.count(f"hardware fixes: {CAMERA} left out"), 2)
        self.assertNotIn("-S ", (self.outside / "run/pacman.log").read_text())

    def test_it_is_set_up_where_its_packages_are_installed(self):
        out = self.run_apply("""
bash "$apply" apply || exit 9
[ -e "$marker" ] && echo MARKER
grep -x galaxybook5-camera "$ledger"
""", installed=PACKAGES)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout.split(), ["MARKER", CAMERA])
        self.assertNotIn("left out", out.stderr)

    def test_its_marker_goes_once_a_package_is_gone(self):
        out = self.run_apply("""
bash "$apply" apply || exit 9
echo mars-camera-dkms >/run/installed
bash "$apply" check
bash "$apply" apply || exit 9
[ -e "$marker" ] || echo gone
grep -x galaxybook5-camera "$ledger" || echo unlisted
""", installed=PACKAGES)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout.splitlines(),
                         [f"remove {MARKER} (a hardware fix this machine no longer has)", "gone", "unlisted"])

    def test_a_fix_with_an_ordinary_package_is_set_up_beside_one_left_out(self):
        self.machine.pci("14e4", "43a0")
        out = self.run_apply("""
bash "$apply" apply >/dev/null || exit 9
ls /usr/lib/mars/hw/fixes
cat "$ledger" /var/lib/mars/hw-packages
""")
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout.split(), ["broadcom-wl", "broadcom-wl", "broadcom-wl-dkms"])
        self.assertIn(f"hardware fixes: {CAMERA} left out", out.stderr)
        self.assertIn("-S --needed --noconfirm broadcom-wl-dkms\n",
                      (self.outside / "run/pacman.log").read_text())

    def test_a_usb_fix_set_up_before_stays_unplugged_only_while_its_mars_package_is_here(self):
        (self.repo / "src/mars-hw/fixes/usb-thing.toml").write_text(USB_FIX)
        self.machine.usb("1234", "5678")
        out = self.run_apply(f"""
fixes=/usr/lib/mars/hw/fixes
bash "$apply" apply || exit 9
ls $fixes
rm -r {self.machine.root}/sys/bus/usb/devices/*
bash "$apply" apply || exit 9
ls $fixes
: >/run/installed
bash "$apply" apply || exit 9
ls $fixes; cat "$ledger"; echo end
""", installed=("mars-usb-dkms",))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout.split(), ["usb-thing", "usb-thing", "end"])
        self.assertIn("usb-thing left out", out.stderr.splitlines()[-1])

    def option_fix(self, script: str):
        """A fix with a kernel option, on a machine whose /etc holds only what script puts there."""
        self.machine.dmi(sys_vendor="ASUSTeK COMPUTER INC.", board_name="FA506NCG")
        out = self.run_apply(OPTION_FIX + script)
        self.assertEqual(out.returncode, 0, out.stderr)
        return out

    def test_a_kernel_option_is_never_a_unified_images_whole_command_line(self):
        for before in ("", "mkdir /etc/cmdline.d; echo quiet >/etc/cmdline.d/splash.conf\n",
                       "mkdir /etc/kernel; echo '# root=/dev/sda2' >/etc/kernel/cmdline\n"):
            with self.subTest(before=before):
                out = self.option_fix(UNIFIED + before + """
bash "$apply" check
bash "$apply" apply || exit 9
state
""")
                self.assertEqual(out.stdout.split(), ["nolink", "nofile", "nomarker", "unlisted"])
                self.assertEqual(out.stderr.count(f"hardware fixes: {OPTION} left out"), 2)
                self.assertIn("/etc/kernel/cmdline", out.stderr)

    def test_a_kernel_option_joins_the_command_line_that_is_there(self):
        for before in ("mkdir /etc/kernel; echo 'root=/dev/sda2 rw' >/etc/kernel/cmdline\n",
                       "mkdir /etc/cmdline.d; echo 'rw root=/dev/sda2' >/etc/cmdline.d/root.conf\n"):
            with self.subTest(before=before):
                out = self.option_fix(UNIFIED + before + """
bash "$apply" apply | sort -u || exit 9
state
bash "$apply" check
""")
                self.assertEqual(out.stdout.split(), ["grub", "initcpio", "link", "file", "marker", "listed"])
                self.assertNotIn("left out", out.stderr)

    def test_without_a_unified_image_the_option_goes_to_the_boot_menu_and_no_link_is_made(self):
        out = self.option_fix("""
mkdir /etc/mkinitcpio.d
printf '%s\n' "PRESETS=('default')" '#default_uki="/efi/EFI/Linux/arch.efi"' >/etc/mkinitcpio.d/linux.preset
bash "$apply" apply | sort -u || exit 9
state
bash "$apply" check
""")
        self.assertEqual(out.stdout.split(), ["grub", "initcpio", "nolink", "file", "marker", "listed"])
        self.assertNotIn("left out", out.stderr)

    def test_a_link_left_as_the_only_command_line_goes_and_the_image_is_made_again(self):
        out = self.option_fix(UNIFIED + """
mkdir /etc/kernel
echo 'root=/dev/sda2 rw' >/etc/kernel/cmdline
bash "$apply" apply >/dev/null || exit 9
rm /etc/kernel/cmdline
bash "$apply" apply | sort -u || exit 9
state
""")
        self.assertEqual(out.stdout.split(), ["grub", "initcpio", "nolink", "nofile", "nomarker", "unlisted"])


if __name__ == "__main__":
    unittest.main()
