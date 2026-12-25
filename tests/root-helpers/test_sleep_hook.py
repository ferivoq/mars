import subprocess
import unittest

import support
from fakes_store_vpn import BASH, TempRoot

BUSCTL = """#!/bin/sh
echo "$@" >> "$FAKE/busctl.log"
for last; do :; done
case " $* " in
  *" get-property "*) echo "b $(cat "$FAKE/powered")" ;;
  *" set-property "*)
    if [ "$last" = true ] && [ -s "$FAKE/refusals" ]; then
      sed -i 1d "$FAKE/refusals"
      exit 1
    fi
    echo "$last" > "$FAKE/powered" ;;
esac
"""
SILENT = '#!/bin/sh\necho "${0##*/} $@" >> "$FAKE/others.log"\n'


class SleepHook(unittest.TestCase):
    def setUp(self):
        root = TempRoot()
        self.addCleanup(root.close)
        self.base = root.path
        self.commands = self.base / "commands"
        self.commands.mkdir()
        self.command("busctl", BUSCTL)
        for name in ("rfkill", "systemctl", "iw", "dmesg", "chgrp"):
            self.command(name, SILENT)
        for folder in ("run", "var/lib", "dev", "sys/power", "sys/class/bluetooth/hci0", "sys/class/bluetooth/hci0:12"):
            (self.base / folder).mkdir(parents=True)
        text = (support.HELPERS / "sleep-hook").read_text()
        for folder in ("/run/", "/var/lib/", "/sys/", "/dev/kmsg", "/proc/"):
            self.assertIn(folder, text)
            text = text.replace(folder, f"{self.base}{folder}")
        self.hook = self.base / "sleep-hook"
        self.hook.write_text(text)

    def command(self, name: str, text: str):
        path = self.commands / name
        path.write_text(text)
        path.chmod(0o755)

    def bluetooth(self, state: str | None = None) -> str:
        path = self.base / "powered"
        if state is not None:
            path.write_text(state + "\n")
        return path.read_text().strip()

    def run_hook(self, phase: str):
        env = {"PATH": f"{self.commands}:/usr/bin:/bin", "FAKE": str(self.base)}
        done = subprocess.run([BASH, "--posix", str(self.hook), phase, "suspend"], env=env, timeout=20)
        self.assertEqual(done.returncode, 0)

    def set_calls(self) -> list[str]:
        return [line for line in (self.base / "busctl.log").read_text().splitlines() if "set-property" in line]

    def test_bluetooth_that_was_on_is_off_asleep_and_back_after(self):
        self.bluetooth("true")
        self.run_hook("pre")
        self.assertEqual(self.bluetooth(), "false")
        self.run_hook("post")
        self.assertEqual(self.bluetooth(), "true")
        self.assertFalse((self.base / "run/mars-sleep").exists())

    def test_bluetooth_that_was_off_stays_off(self):
        self.bluetooth("false")
        self.run_hook("pre")
        self.run_hook("post")
        self.assertEqual(self.bluetooth(), "false")
        self.assertEqual(self.set_calls(), [])

    def test_an_adapter_slow_to_come_back_is_asked_again(self):
        self.bluetooth("true")
        self.run_hook("pre")
        (self.base / "refusals").write_text("one\ntwo\n")
        self.run_hook("post")
        self.assertEqual(self.bluetooth(), "true")

    def test_nothing_is_blocked_that_a_restart_would_bring_back(self):
        self.bluetooth("true")
        self.run_hook("pre")
        self.run_hook("post")
        self.assertNotIn("rfkill", (self.base / "others.log").read_text())

    def test_a_connection_of_the_adapter_is_not_taken_for_an_adapter(self):
        self.bluetooth("true")
        self.run_hook("pre")
        self.assertFalse([call for call in self.set_calls() if "hci0:12" in call])


if __name__ == "__main__":
    unittest.main()
