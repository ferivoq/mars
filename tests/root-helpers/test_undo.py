import json
import os
import re
import shutil
import signal
import socket
import subprocess
import tempfile
import time
import unittest
from pathlib import Path
from xml.etree import ElementTree

import support

UNDO = support.REPO / "src/mars-undo"
UNDO_TO = "com.marslinux.undo.undo-to"
MANAGE_UNITS = "org.freedesktop.systemd1.manage-units"


class Policy(unittest.TestCase):
    def actions(self):
        policy = ElementTree.parse(UNDO / "com.marslinux.undo.policy")
        return {action.get("id"): action for action in policy.getroot().iter("action")}

    def test_the_policy_holds_only_undo_to(self):
        self.assertEqual(set(self.actions()), {UNDO_TO})

    def test_undo_to_runs_only_the_installed_script_with_its_verb(self):
        annotations = {a.get("key"): a.text for a in self.actions()[UNDO_TO].iter("annotate")}
        self.assertEqual(annotations, {
            "org.freedesktop.policykit.exec.path": "/usr/lib/mars-undo/mars-undo",
            "org.freedesktop.policykit.exec.argv1": "undo-to",
        })

    def test_undo_to_takes_an_admin_s_password_every_time_everywhere(self):
        defaults = {child.tag: child.text for child in self.actions()[UNDO_TO].find("defaults")}
        self.assertEqual(defaults, {"allow_any": "auth_admin", "allow_inactive": "auth_admin",
                                    "allow_active": "auth_admin"})

    def test_the_message_says_what_is_undone(self):
        self.assertIn("undo", self.actions()[UNDO_TO].findtext("message"))

    def test_the_makefile_installs_the_policy_the_rule_and_the_cancel_unit(self):
        makefile = (UNDO / "Makefile").read_text()
        for line in ("install -Dm644 com.marslinux.undo.policy "
                     "$(DESTDIR)/usr/share/polkit-1/actions/com.marslinux.undo.policy",
                     "install -Dm644 mars-undo-cancel.service "
                     "$(DESTDIR)/usr/lib/systemd/system/mars-undo-cancel.service",
                     "install -Dm644 50-mars-undo.rules "
                     "$(DESTDIR)/usr/share/polkit-1/rules.d/50-mars-undo.rules"):
            self.assertIn(line, makefile)


RULES = UNDO / "50-mars-undo.rules"
JS_RUNTIME = shutil.which("node") or shutil.which("bun")

# polkit's rule API, enough for one rule: the answer for one action and subject, as JSON
HARNESS = """
const fs = require("fs");
const [rulesPath, actionJson, subjectJson] = process.argv.slice(-3);
const rules = [];
const polkit = {Result: {YES: "yes", NO: "no", AUTH_ADMIN: "auth_admin",
                         AUTH_ADMIN_KEEP: "auth_admin_keep", NOT_HANDLED: null},
                addRule: (rule) => rules.push(rule), log: () => {}};
new Function("polkit", fs.readFileSync(rulesPath, "utf8"))(polkit);
const details = JSON.parse(actionJson);
const action = {id: details.id, lookup: (key) => details[key]};
const subject = JSON.parse(subjectJson);
let answer = null;
for (const rule of rules) {
  answer = rule(action, subject);
  if (answer !== null && answer !== undefined) break;
}
process.stdout.write(JSON.stringify(answer === undefined ? null : answer));
"""

SEAT = {"local": True, "active": True, "user": "alice", "isInGroup": None}


class Rules(unittest.TestCase):
    def code(self):
        return "\n".join(line for line in RULES.read_text().splitlines()
                         if not line.lstrip().startswith("//"))

    def test_yes_is_said_once_and_only_at_the_seat_to_starting_two_named_units(self):
        code = self.code()
        self.assertEqual(code.count("polkit.Result.YES"), 1)
        self.assertEqual(re.findall(r'action\.id\s*!==\s*"([^"]+)"', code), [MANAGE_UNITS])
        self.assertEqual(sorted(re.findall(r'unit\s*===\s*"([^"]+)"', code)),
                         ["mars-undo-cancel.service", "mars-undo-now.service"])
        self.assertIn('action.lookup("verb") === "start"', code)
        self.assertIn("subject.local && subject.active", code)
        self.assertNotIn(UNDO_TO, code)
        for loose in ("indexOf", "startsWith", "match(", "RegExp", "isInGroup"):
            self.assertNotIn(loose, code)

    def answer(self, unit, verb="start", action_id=MANAGE_UNITS, **subject):
        details = {"id": action_id, "unit": unit, "verb": verb}
        with tempfile.TemporaryDirectory() as folder:
            harness = Path(folder) / "harness.js"
            harness.write_text(HARNESS)
            done = subprocess.run([JS_RUNTIME, str(harness), str(RULES), json.dumps(details),
                                   json.dumps({**SEAT, **subject})],
                                  capture_output=True, text=True, timeout=30, check=True)
        return json.loads(done.stdout)

    @unittest.skipUnless(JS_RUNTIME, "no JavaScript runtime to run the rule")
    def test_the_seat_may_start_the_cancel_and_the_undo(self):
        self.assertEqual(self.answer("mars-undo-cancel.service"), "yes")
        self.assertEqual(self.answer("mars-undo-now.service"), "yes")

    @unittest.skipUnless(JS_RUNTIME, "no JavaScript runtime to run the rule")
    def test_off_the_seat_the_cancel_is_left_to_systemd_s_admin_prompt(self):
        self.assertIsNone(self.answer("mars-undo-cancel.service", local=False))
        self.assertIsNone(self.answer("mars-undo-cancel.service", active=False))
        self.assertIsNone(self.answer("mars-undo-cancel.service", local=False, active=False))

    @unittest.skipUnless(JS_RUNTIME, "no JavaScript runtime to run the rule")
    def test_only_start_and_only_these_units(self):
        for verb in ("stop", "restart", "reload", "enable", "", None):
            self.assertIsNone(self.answer("mars-undo-cancel.service", verb=verb))
        for unit in ("mars-undo-cancel", "mars-undo-cancel.service ", "mars-undo-after.service",
                     "mars-undo-cancel@x.service", "../mars-undo-cancel.service", "", None):
            self.assertIsNone(self.answer(unit))
        self.assertIsNone(self.answer("mars-undo-cancel.service", action_id=UNDO_TO))


class Disk(unittest.TestCase):
    """What mars-undo makes of the installer's layouts: its functions, with stand-ins for what they ask."""

    def ask(self, code, **answers):
        """The output of code run after the script's functions; answers are the stand-ins' cases by command."""
        script = (UNDO / "mars-undo").read_text().split("\ncase ${1:-} in\n")[0]
        with tempfile.TemporaryDirectory() as folder:
            for command, cases in answers.items():
                stub = Path(folder) / command
                stub.write_text('#!/bin/bash\ncase "$*" in\n' + "".join(
                    f'  "{asked}") echo "{told}" ;;\n' for asked, told in cases.items()) + "  *) exit 1 ;;\nesac\n")
                stub.chmod(0o755)
            script = script.replace("export PATH=/usr/bin", f"export PATH={folder}:/usr/bin")
            asks = Path(folder) / "asks"
            asks.write_text(f"{script}\n{code}\n")
            done = subprocess.run(["/bin/bash", str(asks)], capture_output=True, text=True, timeout=20)
        return done.stdout.strip()

    def test_the_boot_partition_is_efi_or_beside_windows_boot(self):
        efi, boot = "--fstab -n -t vfat -M /efi", "--fstab -n -t vfat -M /boot"
        for fstab, partition in (({efi: "x"}, "/efi"), ({efi: "x", boot: "x"}, "/boot"), ({boot: "x"}, "/efi"), ({}, "/efi")):
            with self.subTest(fstab=fstab):
                self.assertEqual(self.ask('echo "$esp $image"', findmnt=fstab),
                                 f"{partition} {partition}/EFI/mars/mars.efi")

    def layout(self, root, snapshots, state):
        return self.ask("undo_layout && echo yes || echo no", findmnt={
            "-no SOURCE /": root, "-no SOURCE /.snapshots": snapshots, "-no SOURCE /var/lib/mars-boot": state})

    def test_an_undo_needs_the_subvolumes_on_one_disk_encrypted_or_not(self):
        for disk in ("/dev/mapper/root", "/dev/nvme0n1p2"):
            with self.subTest(disk=disk):
                self.assertEqual(self.layout(f"{disk}[/@]", f"{disk}[/@snapshots]", f"{disk}[/@boot-state]"), "yes")
                self.assertEqual(self.layout(f"{disk}[/@]", "/dev/sdb1[/@snapshots]", f"{disk}[/@boot-state]"), "no")
                self.assertEqual(self.layout(f"{disk}[/@]", f"{disk}[/@snapshots]", f"{disk}[/@]"), "no")
                self.assertEqual(self.layout(disk, f"{disk}[/@snapshots]", f"{disk}[/@boot-state]"), "no")

    def test_the_initrd_reads_the_boot_partition_the_image_came_from(self):
        said = self.ask("loader_var() { echo \"$1\"; }; mkdir() { :; }; mount() { echo \"$3\"; }; mount_esp",
                        udevadm={"wait --timeout 15 /dev/disk/by-partuuid/stubdevicepartuuid": ""})
        self.assertEqual(said, "/dev/disk/by-partuuid/stubdevicepartuuid")

    def test_the_initrd_opens_the_disk_the_system_is_mounted_from(self):
        said = self.ask("take_back() { :; }; mkdir() { :; }; mount() { echo \"$5\"; return 1; }; initrd",
                        systemctl={"show -P What sysroot.mount": "/dev/disk/by-partuuid/a0"})
        self.assertEqual(said, "/dev/disk/by-partuuid/a0")

    # the loader's variables as files, and bootctl's one verb used on them
    LOADER = """
state=$1; windows_first=$state/windows-first; kernels_owed=$state/kernels-owed; undoing=$state/undoing
loader_var() { [ -e "$state/$1" ] && cat "$state/$1"; }
set_first_entry() {
  [ ! -e "$state/stuck" ] || return 1
  if [ -n "$2" ]; then echo "$2" >"$state/LoaderEntry${1^}"; else rm -f "$state/LoaderEntry${1^}"; fi
}
"""

    def loader(self, code, **variables):
        """What is left of the loader's choices, and of mars-undo's note of them, after code."""
        with tempfile.TemporaryDirectory() as folder:
            for name, value in variables.items():
                (Path(folder) / name).write_text(value + "\n")
            self.ask(f"set -- {folder}\n{self.LOADER}\n{code}")
            return {path.name: path.read_text().strip() for path in Path(folder).iterdir()}

    def test_windows_starts_by_itself_again_once_an_update_is_proven(self):
        for picked in ({"LoaderEntryDefault": "auto-windows"}, {"LoaderEntryPreferred": "auto-windows"},
                       {"LoaderEntryDefault": "auto-windows", "LoaderEntryPreferred": "auto-windows"}):
            with self.subTest(picked=picked):
                noted = "\n".join(sorted(name.removeprefix("LoaderEntry").lower() for name in picked))
                tried = self.loader("clear_default_entry; clear_default_entry", **picked)
                self.assertEqual(tried, {"windows-first": noted})
                self.assertEqual(self.loader("give_windows_back", **tried), picked)

    def test_only_windows_comes_back_and_never_over_a_later_choice(self):
        self.assertEqual(self.loader("clear_default_entry; give_windows_back", LoaderEntryDefault="mars.conf"), {})
        kept = {"LoaderEntryPreferred": "mars.conf"}
        self.assertEqual(self.loader("clear_default_entry; give_windows_back", **kept), kept)
        self.assertEqual(self.loader("clear_default_entry; echo mars.conf >\"$state/LoaderEntryDefault\"; give_windows_back",
                                     LoaderEntryDefault="auto-windows"), {"LoaderEntryDefault": "mars.conf"})
        for noted, picked in (("preferred", "LoaderEntryDefault"), ("default", "LoaderEntryPreferred")):
            with self.subTest(noted=noted, picked=picked):
                later = {picked: "mars.conf"}
                self.assertEqual(self.loader("give_windows_back", **{"windows-first": noted}, **later), later)
        noted = {"windows-first": "default", "stuck": ""}
        self.assertEqual(self.loader("give_windows_back", **noted), noted)

    def test_the_preferred_entry_is_written_as_the_loader_reads_it(self):
        script = (UNDO / "mars-undo").read_text()
        body = script[script.index("set_first_entry() {"):script.index("# one field of `btrfs subvolume show`")]
        with tempfile.TemporaryDirectory() as folder:
            self.assertIn("/sys/firmware/efi/efivars", body)
            body = body.replace("/sys/firmware/efi/efivars", folder)
            variable = Path(folder) / "LoaderEntryPreferred-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f"
            self.ask(f"{body}\nset_first_entry preferred auto-windows")
            self.assertEqual(variable.read_bytes(), b"\x07\0\0\0" + "auto-windows\0".encode("utf-16-le"))
            self.ask(f"{body}\nchattr() {{ :; }}\nset_first_entry preferred ''")
            self.assertFalse(variable.exists())

    # after, on a boot partition and records in a folder; what it asks of the system stands in
    AFTER = LOADER + """
esp=$state/esp; image=$esp/EFI/mars/mars.efi; held=$state/held; top=$state/top
for name in sign_systemd_boot lock_undo_to write_history snapper_root mount umount sync held_conf_sync sleep; do eval "$name() { :; }"; done
image_whole() { [ -s "$1" ]; }; read_undoing() { return 1; }; packages_brought_by() { :; }; held_installed() { :; }
unmark() { :; }; cancel_pending() { :; }; findmnt() { echo /dev/sda2; }
restore_kernels() { if [ -e "$state/full" ]; then : >"$kernels_owed"; else rm -f "$kernels_owed"; fi; }
"""

    def test_an_undo_is_over_though_the_kernel_could_not_be_put_back(self):
        """Its retry must not run the undo again: that would put the old boot image over a later update's."""
        with tempfile.TemporaryDirectory() as folder:
            state = Path(folder)
            for path, text in (("undone", "7\tu-u\t@undone-20261224-010101\twhen\n"), ("images/7.efi", "old"),
                               ("esp/EFI/mars/mars.efi", "undone update's"), ("esp/EFI/mars/undo-7.efi", "old"),
                               ("esp/loader/entries/mars+0-3.conf", ""), ("esp/loader/entries/mars-undo-7.conf", ""),
                               ("windows-first", "default\n"), ("full", "")):
                (state / path).parent.mkdir(parents=True, exist_ok=True)
                (state / path).write_text(text)
            image, code = state / "esp/EFI/mars/mars.efi", f"set -- {folder}\n{self.AFTER}\nafter"
            self.ask(code)
            self.assertEqual(image.read_text(), "old")
            self.assertFalse((state / "undone").exists())
            self.assertTrue((state / "undone-handled").exists() and (state / "kernels-owed").exists())
            self.assertEqual((state / "LoaderEntryDefault").read_text(), "auto-windows\n")
            self.assertEqual([path.name for path in (state / "esp/loader/entries").iterdir()], ["mars.conf"])
            image.write_text("later update's")
            (state / "full").unlink()
            self.ask(code)
            self.assertEqual(image.read_text(), "later update's")
            self.assertFalse((state / "kernels-owed").exists())
        self.assertIn("ConditionPathExists=|/var/lib/mars-boot/kernels-owed\n",
                      (UNDO / "mars-undo-after.service").read_text())

    def test_windows_is_given_back_at_a_start_unless_mars_is_being_tried(self):
        """An undo that couldn't be done, or a give-back that was cut off, runs no check that would do it."""
        for files, entry, given in ((("undo-missing",), "mars.conf", True), ((), "mars.conf", True),
                                    ((), "mars+2-1.conf", False), (("undoing",), "mars.conf", False)):
            with self.subTest(files=files, entry=entry), tempfile.TemporaryDirectory() as folder:
                state = Path(folder)
                (state / "esp/loader/entries").mkdir(parents=True)
                (state / "esp/loader/entries" / entry).write_text("title Mars\n")
                for name in files:
                    (state / name).write_text("7\tu-u\n")
                (state / "windows-first").write_text("default\n")
                self.ask(f"set -- {folder}\n{self.AFTER}\nafter")
                self.assertEqual((state / "LoaderEntryDefault").exists(), given)
                self.assertEqual((state / "windows-first").exists(), not given)
        self.assertIn("ConditionPathExists=|/var/lib/mars-boot/windows-first\n",
                      (UNDO / "mars-undo-after.service").read_text())

    def test_an_undo_taken_back_gives_the_boot_choices_back_unless_mars_is_being_tried(self):
        code = ("esp=$state/esp; read_undoing() { armed= armed_before= armed_state=armed armed_entry=- armed_default=mars.conf; }; "
                "undo_ran() { return 1; }; undo_numbers() { :; }; write_history() { :; }; sync() { :; }; "
                "bootctl() { echo \"$2\" >\"$state/LoaderEntryDefault\"; }; armed=; read_undoing; unarm")
        for entry, given in (("mars.conf", True), ("mars+2-1.conf", False)):
            with self.subTest(entry=entry), tempfile.TemporaryDirectory() as folder:
                state = Path(folder)
                (state / "esp/loader/entries").mkdir(parents=True)
                (state / "esp/loader/entries" / entry).write_text("title Mars\n")
                (state / "windows-first").write_text("preferred\n")
                (state / "undoing").write_text("7\n")
                self.ask(f"set -- {folder}\n{self.LOADER}\n{code}")
                self.assertEqual((state / "LoaderEntryPreferred").exists(), given)
                self.assertEqual((state / "LoaderEntryDefault").exists(), given)
                self.assertEqual((state / "windows-first").exists(), not given)

    def test_sleep_lets_go_of_windows_partition_too(self):
        mounted = {"--fstab -n -t vfat -M /boot": "x", "--fstab -n -t vfat -M /efi": "x",
                   "-n -t vfat -M /boot": "x", "-n -t vfat -M /efi": "x"}
        code = ("before_sleep=$(mktemp -u); oneshot_off=$before_sleep.off; main_entry() { echo mars+3.conf; }; lock_undo_to() { :; }; "
                "read_undoing() { return 1; }; loader_var() { return 1; }; umount() { echo \"$1\"; }; "
                "sleep_before; cat \"$before_sleep\"; rm \"$before_sleep\"")
        self.assertEqual(self.ask(code, findmnt=mounted).splitlines(), ["/boot", "/efi", "mars+3.conf"])

    def test_beside_windows_an_undo_puts_the_kernel_the_image_is_built_from_back(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for path, text in (("modules/6.1/pkgbase", "linux"), ("modules/6.1/vmlinuz", "old"),
                               ("modules/6.2/pkgbase", "linux"), ("modules/6.2/vmlinuz", "left over"),
                               ("modules/6.3/pkgbase", "other"), ("modules/6.3/vmlinuz", "other"),
                               ("presets/linux.preset", f'ALL_kver="{root}/boot/vmlinuz-linux"'),
                               ("presets/other.preset", 'ALL_kver="/elsewhere"'), ("boot/vmlinuz-linux", "new")):
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text)
            script = (UNDO / "mars-undo").read_text()
            body = script[script.index("restore_kernels() {"):script.index("undone_count() {")]
            for old, new in (("/usr/lib/modules", f"{root}/modules"), ("/etc/mkinitcpio.d", f"{root}/presets"),
                             ('rm -f "$kernels_owed"', 'echo done'), (': >"$kernels_owed"', "echo owed")):
                self.assertIn(old, body)
                body = body.replace(old, new)
            said = self.ask(f"{body}\nesp={root}/boot; sync() {{ :; }}; restore_kernels",
                            pacman={f"-Qqo {root}/modules/6.1/vmlinuz": "linux",
                                    f"-Qqo {root}/modules/6.3/vmlinuz": "other"})
            self.assertEqual(said, "done")
            full = self.ask(f"{body}\nesp={root}/boot; cmp() {{ return 1; }}; esp_put() {{ return 1; }}; restore_kernels",
                            pacman={f"-Qqo {root}/modules/6.1/vmlinuz": "linux"})
            self.assertEqual(full, "owed")
            self.assertEqual({path.name: path.read_text() for path in (root / "boot").iterdir()}, {"vmlinuz-linux": "old"})

    def test_the_installer_s_mark_is_the_one_the_hook_s_drop_in_looks_for(self):
        installer = support.REPO / "src/mars-installer/engine/src/steps/target/boot_files.rs"
        self.assertIn('INSTALLER_LAYOUT_MARKER: &str = "/var/lib/mars-boot/installer-layout"', installer.read_text())

    def hooks(self, before, marked):
        with tempfile.TemporaryDirectory() as folder:
            marker = Path(folder) / "installer-layout"
            if marked:
                marker.touch()
            config = (UNDO / "mkinitcpio.conf").read_text()
            self.assertIn("/var/lib/mars-boot/installer-layout", config)
            config = config.replace("/var/lib/mars-boot/installer-layout", str(marker))
            done = subprocess.run(["/bin/bash", "-euc", f"HOOKS=({before})\n{config}\necho ${{HOOKS[*]}}"],
                                  capture_output=True, text=True, timeout=20, check=True)
        return done.stdout.strip()

    def test_an_install_without_the_hook_gets_it_once_and_other_disks_never(self):
        self.assertEqual(self.hooks("base systemd fsck", True), "base systemd fsck mars-undo")
        self.assertEqual(self.hooks("base mars-undo fsck", True), "base mars-undo fsck")
        self.assertEqual(self.hooks("base systemd fsck", False), "base systemd fsck")


WRAPPER = """#!/bin/bash
[ ! -e {root}/broken-"${{0##*/}}" ] || exit 127
[ "${{@: -1}}" != true ] || exit 0
echo "${{0##*/}} $*" >>{root}/wrapped
while [ "$1" != -- ]; do shift; done
shift
exec "$@"
"""
# USR1 stands in for the INT systemctl sends: bash, unlike pacman, can't catch one it was started ignoring
PACMAN = """#!/bin/bash
echo "pacman $*" >>{root}/order
case " $* " in *" -Syu "*) ;; *) exit 0 ;; esac
trap 'echo stopped >>{root}/order; exit 1' USR1
: >{root}/db/db.lck
[ -e {root}/downloading ] || stat -c '%i %W' {root}/db/db.lck >{root}/state/started
echo working >>{root}/order
for _ in $(seq 15); do sleep 0.1; done
rm {root}/db/db.lck
echo finished >>{root}/order
"""


def ctrl_c_reaches_it():
    """A test run started in the background ignores SIGINT, and bash can't trap one it started with ignored."""
    signal.signal(signal.SIGINT, signal.SIG_DFL)


class Finish(unittest.TestCase):
    """mars-undo finish on throwaway paths, with the real setsid and stand-ins for systemd's tools."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        for name in ("stubs", "state", "db"):
            (self.root / name).mkdir()
        kill = f'#!/bin/bash\necho "$*" >>{self.root}/killed\npkill -USR1 -f "^/bin/bash {self.root}/stubs/pacman"\n'
        for name, text in (("systemd-run", WRAPPER), ("systemd-inhibit", WRAPPER), ("pacman", PACMAN),
                           ("systemctl", kill), ("pacman-conf", f"#!/bin/bash\necho {self.root}/db\n")):
            stub = self.root / "stubs" / name
            stub.write_text(text if name == "systemctl" else text.format(root=self.root))
            stub.chmod(0o755)
        (self.root / "pacman.conf").write_text(f"[options]\nDBPath = {self.root}/db\n")
        text = (UNDO / "mars-undo").read_text()
        for old, new in (("export PATH=/usr/bin", f"export PATH={self.root}/stubs:/usr/bin"),
                         ("/var/lib/mars-boot", f"{self.root}/state"),
                         ('"$root/etc/pacman.conf"', f'"{self.root}/pacman.conf"')):
            self.assertIn(old, text)
            text = text.replace(old, new)
        self.script = self.root / "mars-undo"
        self.script.write_text(text)

    def order(self):
        path = self.root / "order"
        return path.read_text().splitlines() if path.exists() else []

    def until(self, line):
        for _ in range(100):
            if line in self.order():
                return
            time.sleep(0.05)
        self.fail(f"no {line}: {self.order()}")

    def start(self):
        return subprocess.Popen(["/bin/bash", str(self.script), "finish"], stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                start_new_session=True, preexec_fn=ctrl_c_reaches_it)

    def test_it_runs_in_a_scope_holding_off_sleep_and_asks_nothing(self):
        run = self.start()
        said, _ = run.communicate(timeout=20)
        self.assertEqual(run.returncode, 0, said)
        scope, inhibit = (self.root / "wrapped").read_text().splitlines()
        self.assertRegex(scope, r"^systemd-run --scope .*--unit=mars-undo-finish-\d+\.scope -- ")
        self.assertIn("--what=sleep:shutdown --mode=block", inhibit)
        self.assertIn("pacman --noconfirm -Syu", self.order())
        self.assertIn("The update is finished.", said)

    def test_it_repairs_where_systemd_s_tools_do_not_work(self):
        for broken, used in (("systemd-inhibit", "systemd-run"), ("systemd-run", "systemd-inhibit")):
            with self.subTest(broken=broken):
                for old in ("order", "wrapped"):
                    (self.root / old).unlink(missing_ok=True)
                (self.root / f"broken-{broken}").touch()
                run = self.start()
                said, _ = run.communicate(timeout=20)
                self.assertEqual(run.returncode, 0, said)
                self.assertIn("finished", self.order())
                self.assertEqual([line.split()[0] for line in (self.root / "wrapped").read_text().splitlines()], [used])
                (self.root / f"broken-{broken}").unlink()

    def test_a_closed_terminal_leaves_it_to_finish(self):
        run = self.start()
        self.until("working")
        os.killpg(run.pid, signal.SIGHUP)
        run.stdout.close()
        run.wait(20)
        self.assertNotIn("finished", self.order())
        self.until("finished")

    def test_ctrl_c_is_refused_once_packages_are_being_replaced(self):
        run = self.start()
        self.until("working")
        os.killpg(run.pid, signal.SIGINT)
        said, _ = run.communicate(timeout=20)
        self.assertEqual(run.returncode, 0, said)
        self.assertIn("It goes on.", said)
        self.assertIn("finished", self.order())
        self.assertFalse((self.root / "killed").exists())

    def test_without_systemd_run_ctrl_c_and_a_closed_terminal_still_do_not_cut_it_off(self):
        (self.root / "broken-systemd-run").touch()
        for sent, says in ((signal.SIGINT, "It goes on."), (signal.SIGHUP, "")):
            with self.subTest(sent=sent):
                (self.root / "order").unlink(missing_ok=True)
                run = self.start()
                self.until("working")
                os.killpg(run.pid, sent)
                said, _ = run.communicate(timeout=20)
                self.until("finished")
                self.assertIn(says, said)
                self.assertNotIn("stopped", self.order())

    def test_ctrl_c_stops_it_while_downloading(self):
        (self.root / "downloading").touch()
        run = self.start()
        self.until("working")
        os.killpg(run.pid, signal.SIGINT)
        said, _ = run.communicate(timeout=20)
        self.assertNotEqual(run.returncode, 0, said)
        self.assertIn("stopped", self.order())
        self.assertIn("Stopped.", said)
        self.assertNotIn("question", said)
        self.assertRegex((self.root / "killed").read_text(), r"^kill --signal=INT mars-undo-finish-\d+\.scope")


class SnapperConfig(unittest.TestCase):
    """mars-undo's snapper_config: Mars's root config where snapper has none, on throwaway paths."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.snapshots = self.root / "snapshots"
        self.snapshots.mkdir(mode=0o755)
        self.conf = self.root / "etc/snapper/configs/root"
        self.list = self.root / "etc/conf.d/snapper"
        self.list.parent.mkdir(parents=True)
        self.shipped = UNDO / "snapper-root"

    def run_it(self):
        lines = (UNDO / "mars-undo").read_text().splitlines()
        code = []
        for name in ("put", "snapper_config"):
            start = lines.index(f"{name}() {{")
            code += lines[start:function_end(lines, start) + 1]
        paths = (f"snapshots={self.snapshots}\nsnapper_conf={self.conf}\n"
                 f"snapper_list={self.list}\nsnapper_shipped={self.shipped}\n")
        return subprocess.run(["bash", "-c", "set -euo pipefail\n" + paths + "\n".join(code)
                               + "\nif snapper_config; then exit 0; else exit 7; fi"],
                              capture_output=True, text=True, timeout=30).returncode

    def mode(self, path):
        return path.stat().st_mode & 0o777

    def test_a_missing_config_is_mars_s_listed_and_the_snapshots_are_root_s(self):
        self.list.write_text('## Path: System/Snapper\n\nSNAPPER_CONFIGS=""\n')
        self.assertEqual(self.run_it(), 0)
        self.assertEqual(self.conf.read_text(), self.shipped.read_text())
        self.assertEqual((self.mode(self.conf), self.mode(self.snapshots)), (0o640, 0o750))
        self.assertEqual(self.list.read_text(),
                         '## Path: System/Snapper\n\nSNAPPER_CONFIGS="root"\n')
        self.assertEqual([path.name for path in self.conf.parent.iterdir()], ["root"])

    def test_the_machine_s_other_configs_stay_listed(self):
        self.list.write_text('SNAPPER_CONFIGS="home"\n')
        self.assertEqual(self.run_it(), 0)
        self.assertEqual(self.list.read_text(), 'SNAPPER_CONFIGS="root home"\n')

    def test_no_list_is_no_trouble(self):
        self.assertEqual(self.run_it(), 0)
        self.assertEqual(self.list.read_text(), 'SNAPPER_CONFIGS="root"\n')

    def test_a_config_that_is_there_and_all_around_it_stay(self):
        self.conf.parent.mkdir(parents=True)
        self.conf.write_text("the machine's\n")
        self.assertEqual(self.run_it(), 0)
        self.assertEqual(self.conf.read_text(), "the machine's\n")
        self.assertEqual(self.mode(self.snapshots), 0o755)
        self.assertFalse(self.list.exists())

    def test_a_config_that_can_t_be_written_is_a_failure_and_leaves_none(self):
        self.shipped = self.root / "missing"
        self.assertEqual(self.run_it(), 7)
        self.assertFalse(self.conf.exists())

    def test_the_shipped_limits_are_the_ones_apply_sh_sets(self):
        shipped = self.shipped.read_text()
        limits = re.search(r"^snapper_limits=\((.*)\)$", APPLY.read_text(), re.M).group(1)
        for limit in limits.split():
            name, value = limit.split("=")
            self.assertIn(f'\n{name}="{value}"\n', shipped)
        self.assertIn('\nTIMELINE_CREATE="no"\n', shipped)


APPLY = support.REPO / "root/apply.sh"


def function_end(lines, start):
    return next(i for i in range(start, len(lines)) if lines[i] == "}")


def apply_part():
    """apply.sh's snapper settings, from snapper_conf= to the end of set_snapper_limits, and its
    once()."""
    lines = APPLY.read_text().splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith("snapper_conf="))
    setter = next(i for i in range(start, len(lines)) if lines[i].startswith("set_snapper_limits()"))
    once = next(i for i, line in enumerate(lines) if line.startswith("once()"))
    return "\n".join(lines[start:function_end(lines, setter) + 1]
                     + lines[once:function_end(lines, once) + 1])


# snapper, systemd-detect-virt and pgrep as the test sets them up; snapper notes its arguments
FAKES = """
snapper() { echo "$*" >>"$calls"; return ${snapper_fails:-0}; }
systemd-detect-virt() { [ -n "$in_chroot" ]; }
pgrep() { [ -n "$snapperd_runs" ]; }
"""


class SnapperLimits(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        folder = Path(self.folder.name)
        self.conf = folder / "configs/root"
        self.marker = folder / "lib/mars/snapper-limits-1"
        self.bus = folder / "system_bus_socket"
        self.calls = folder / "calls"
        self.env = {}

    def run_part(self, then):
        part = (apply_part()
                .replace("snapper_conf=/etc/snapper/configs/root", f"snapper_conf={self.conf}", 1)
                .replace("snapper_limits_set=/var/lib/mars/snapper-limits-1",
                         f"snapper_limits_set={self.marker}", 1)
                .replace("system_bus=/run/dbus/system_bus_socket", f"system_bus={self.bus}", 1))
        env = {"PATH": "/usr/bin:/bin", "calls": str(self.calls), **self.env}
        return subprocess.run(["bash", "-c", f"{FAKES}{part}\n{then}"], capture_output=True,
                              text=True, timeout=30, env=env)

    def pending(self):
        return self.run_part("snapper_limits_pending").returncode == 0

    def apply(self):
        """apply.sh's step: the limits once, and whether it noted a failure."""
        done = self.run_part("pkg_failed=0\nsnapper_limits_pending && once $snapper_limits_set "
                             "set_snapper_limits\necho $pkg_failed")
        return done.stdout.split()[-1] == "1"

    def snapper_calls(self):
        return self.calls.read_text().splitlines() if self.calls.exists() else []

    def with_config(self, mode=0o600):
        self.conf.parent.mkdir()
        self.conf.write_text('NUMBER_LIMIT="50"\n')
        self.conf.chmod(mode)

    def with_bus(self):
        server = socket.socket(socket.AF_UNIX)
        server.bind(str(self.bus))
        self.addCleanup(server.close)

    def test_the_part_is_the_one_apply_sh_defines(self):
        part = apply_part()
        self.assertIn("snapper_conf=/etc/snapper/configs/root", part)
        self.assertIn("snapper_limits=(NUMBER_LIMIT=2-10 SPACE_LIMIT=0.3 FREE_LIMIT=0.2)", part)
        self.assertIn("snapper_limits_set=/var/lib/mars/snapper-limits-1", part)
        self.assertIn("system_bus=/run/dbus/system_bus_socket", part)

    def test_nothing_is_pending_without_snapper_s_root_config(self):
        self.assertFalse(self.pending())
        self.assertFalse(self.apply())
        self.assertEqual(self.snapper_calls(), [])
        self.assertFalse(self.marker.exists())

    def test_a_config_check_can_t_read_is_pending_until_the_marker(self):
        self.with_config(mode=0o000)
        self.assertTrue(self.pending())
        self.marker.parent.mkdir(parents=True)
        self.marker.touch(mode=0o000)
        self.assertFalse(self.pending())

    def test_apply_sets_them_through_snapperd_once_and_notes_it_world_readable(self):
        self.with_config()
        self.with_bus()
        self.assertFalse(self.apply())
        self.assertEqual(self.snapper_calls(),
                         ["-c root set-config NUMBER_LIMIT=2-10 SPACE_LIMIT=0.3 FREE_LIMIT=0.2"])
        self.assertEqual(self.marker.stat().st_mode & 0o777, 0o644)
        self.assertFalse(self.pending())

    def test_an_admin_s_later_values_stay(self):
        self.with_config()
        self.with_bus()
        self.apply()
        self.conf.write_text('NUMBER_LIMIT="4"\n')
        self.assertFalse(self.pending())
        self.assertFalse(self.apply())
        self.assertEqual(len(self.snapper_calls()), 1)
        self.assertEqual(self.conf.read_text(), 'NUMBER_LIMIT="4"\n')

    def test_a_failure_is_noted_and_tried_again_next_run(self):
        self.with_config()
        self.with_bus()
        self.env["snapper_fails"] = "1"
        self.assertTrue(self.apply())
        self.assertFalse(self.marker.exists())
        self.assertTrue(self.pending())
        del self.env["snapper_fails"]
        self.assertFalse(self.apply())
        self.assertEqual(len(self.snapper_calls()), 2)
        self.assertTrue(self.marker.exists())

    def test_into_the_file_only_without_a_bus_and_without_snapperd(self):
        self.with_config()
        self.assertFalse(self.apply())
        self.assertEqual(self.snapper_calls(), [
            "--no-dbus -c root set-config NUMBER_LIMIT=2-10 SPACE_LIMIT=0.3 FREE_LIMIT=0.2"])

    def test_a_chroot_with_the_host_s_bus_writes_the_file(self):
        self.with_config()
        self.with_bus()
        self.env["in_chroot"] = "1"
        self.assertFalse(self.apply())
        self.assertEqual([call.split()[0] for call in self.snapper_calls()], ["--no-dbus"])

    def test_never_behind_a_running_snapperd_s_back(self):
        self.with_config()
        self.env["snapperd_runs"] = "1"
        self.assertTrue(self.apply())
        self.assertEqual(self.snapper_calls(), [])
        self.assertFalse(self.marker.exists())
        self.env["in_chroot"] = "1"
        self.with_bus()
        self.assertTrue(self.apply())
        self.assertEqual(self.snapper_calls(), [])

    def test_check_reports_it_and_apply_sets_it_once_before_any_pacman_run(self):
        apply = APPLY.read_text()
        as_root = apply.index('\n[ "$EUID" -eq 0 ] || {')
        check = apply[apply.index('if [ "$mode" = check ]; then'):as_root]
        self.assertIn("snapper_limits_pending && pending+=(", check)
        setting = apply.index("snapper_limits_pending && once $snapper_limits_set "
                              "set_snapper_limits\n")
        self.assertGreater(setting, apply.index("\nonce() {"))
        self.assertGreater(setting, as_root)
        self.assertLess(setting, apply.index("/usr/lib/mars/root/repos || pkg_failed=1"))
        self.assertLess(setting, apply.index("pacman -Rn --noconfirm"))
        self.assertNotIn("--no-dbus", apply[as_root:])


def makefile_sources(makefile):
    """The repo files a Makefile's install lines copy, relative to its folder."""
    sources = []
    for line in makefile.splitlines():
        command = line.strip().split("|| ")[-1].split()
        options = [arg for arg in command if arg.startswith("-")]
        if command[:1] != ["install"] or any("d" in option for option in options):
            continue
        args, skip = [], False
        for arg in command[1:]:
            if skip:
                skip = False
            elif arg == "-t":
                skip = True
            elif not arg.startswith("-"):
                args.append(arg)
        sources += args if "-t" in command else args[:-1]
    return sources


class MakefileInstalls(unittest.TestCase):
    def test_every_file_the_makefile_installs_is_in_the_repo(self):
        sources = makefile_sources((UNDO / "Makefile").read_text())
        self.assertIn("mars-undo", sources)
        self.assertIn("watch", sources)
        self.assertIn("mars-undo-notice.path", sources)
        self.assertNotIn("../mars-undo-sleep.service", sources)
        self.assertEqual([source for source in sources if not (UNDO / source).is_file()], [])


if __name__ == "__main__":
    unittest.main()
