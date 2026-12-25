import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

import support

LOCKED = ["--locked-cmd", "start the lock; now"]


class SessionHyprland(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.runtime = Path(tmp.name)
        self.notes = self.runtime / "mars"
        fake = self.runtime / "Hyprland"
        fake.write_text('#!/bin/sh\nprintf "%s\\n" "$@"\n')
        fake.chmod(0o755)

    def start(self, *args):
        env = {"PATH": f"{self.runtime}:/usr/bin", "XDG_RUNTIME_DIR": str(self.runtime)}
        done = subprocess.run([support.HELPERS / "session-hyprland", *args], env=env, capture_output=True, text=True, check=True)
        return done.stdout.splitlines()

    def test_first_start_passes_everything_on(self):
        self.assertEqual(self.start("--watchdog-fd", "4", *LOCKED), ["--watchdog-fd", "4", *LOCKED])
        self.assertFalse(self.notes.exists())

    def test_a_crash_keeps_the_settings_and_the_lock(self):
        self.assertEqual(self.start("--watchdog-fd", "4", "--safe-mode", "--locked", *LOCKED), ["--watchdog-fd", "4", *LOCKED])
        self.assertTrue((self.notes / "desktop-recovered").exists())
        self.assertTrue((self.notes / "desktop-locked").exists())

    def test_the_third_crash_in_five_minutes_gets_safe_mode(self):
        self.assertNotIn("--safe-mode", self.start("--safe-mode"))
        self.assertNotIn("--safe-mode", self.start("--safe-mode"))
        self.assertIn("--safe-mode", self.start("--safe-mode"))

    def test_old_crashes_do_not_count(self):
        self.notes.mkdir()
        (self.notes / "desktop-crashes").write_text(f"{int(time.time()) - 400}\n" * 2)
        self.assertNotIn("--safe-mode", self.start("--safe-mode"))

    def test_the_session_starts_it_where_every_install_has_it(self):
        unit = (support.HELPERS.parent / "systemd/system/mars-session@.service").read_text()
        self.assertIn("--path /usr/lib/mars/root/session-hyprland -- --locked-cmd", unit)
        self.assertTrue(os.access(support.HELPERS / "session-hyprland", os.X_OK))


if __name__ == "__main__":
    unittest.main()
