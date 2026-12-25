"""root/etc/polkit-1/rules.d/50-mars-store-lists.rules, run by Node against a stand-in for polkit:
only starting that one unit, from the seat, goes without a password. Its unit takes no input."""

import json
import os
import shlex
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

import support

RULE = support.REPO / "root/etc/polkit-1/rules.d/50-mars-store-lists.rules"
UNIT = support.REPO / "root/etc/systemd/system/mars-store-lists.service"
MANAGE = "org.freedesktop.systemd1.manage-units"
LISTS = "mars-store-lists.service"
SEAT = {"local": True, "active": True}
RUNNER = r"""
const [source, questions] = JSON.parse(require("fs").readFileSync(0, "utf8"));
const added = [];
const polkit = {Result: {YES: "yes", NOT_HANDLED: null}, addRule: (rule) => added.push(rule)};
new Function("polkit", source)(polkit);
console.log(JSON.stringify(questions.map(([id, details, subject]) =>
  added[0]({id, lookup: (key) => details[key]}, subject))));
"""


@unittest.skipUnless(shutil.which("node"), "needs node to run polkit's JavaScript")
class StoreListsRule(unittest.TestCase):
    def answer(self, action=MANAGE, unit=LISTS, verb="start", subject=None):
        question = [action, {"unit": unit, "verb": verb}, subject or SEAT]
        ran = subprocess.run(["node", "-e", RUNNER], input=json.dumps([RULE.read_text(), [question]]),
                             capture_output=True, text=True, check=True, timeout=30)
        return json.loads(ran.stdout)[0]

    def test_the_seat_starts_it_without_a_password(self):
        self.assertEqual(self.answer(), "yes")

    def test_nobody_away_from_the_seat_does(self):
        for subject in ({"local": False, "active": True}, {"local": True, "active": False}):
            with self.subTest(subject=subject):
                self.assertIsNone(self.answer(subject=subject))

    def test_no_other_unit_verb_or_action_is_let_through(self):
        for asked in ({"unit": "sshd.service"}, {"unit": f"x{LISTS}"}, {"unit": f"{LISTS}.service"},
                      {"verb": "stop"}, {"verb": "restart"}, {"verb": "set-property"},
                      {"action": "org.freedesktop.systemd1.manage-unit-files"}):
            with self.subTest(asked=asked):
                self.assertIsNone(self.answer(**asked))


class StoreListsUnit(unittest.TestCase):
    def test_it_only_syncs_and_reads_nothing_of_a_user(self):
        lines = UNIT.read_text().splitlines()
        self.assertEqual([line for line in lines if line.startswith("ExecStart")],
                         ["ExecStart=/usr/bin/pacman -Sy --noconfirm"])
        self.assertIn("ProtectHome=yes", lines)

    def test_stopping_it_lets_pacman_take_its_lock_away(self):
        self.assertIn("KillSignal=SIGINT", UNIT.read_text().splitlines())

    def test_it_runs_only_while_a_list_is_missing(self):
        with tempfile.TemporaryDirectory() as folder:
            conf = Path(folder, "pacman-conf")
            conf.write_text("#!/bin/sh\necho core\necho mars\n")
            conf.chmod(0o755)
            line = next(line for line in UNIT.read_text().splitlines() if line.startswith("ExecCondition="))
            command = line.removeprefix("ExecCondition=").replace("$$", "$").replace("/var/lib/pacman/sync", folder)
            env = dict(os.environ, PATH=f"{folder}:{os.environ['PATH']}")

            def would_run():
                return subprocess.run(shlex.split(command), env=env, timeout=30).returncode == 0

            self.assertTrue(would_run())
            Path(folder, "core.db").touch()
            self.assertTrue(would_run())
            Path(folder, "mars.db").touch()
            self.assertFalse(would_run())


if __name__ == "__main__":
    unittest.main()
