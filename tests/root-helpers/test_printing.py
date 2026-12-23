import os
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import support

printing = support.load("printing")

CUPS = b"User 209\nSystemGroup sys root wheel\nPeerCred on\n"
AVAHI = b"[server]\n#host-name=foo\nuse-ipv4=yes\n"


class Printing(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.root)
        self.addCleanup(os.umask, os.umask(0o022))
        self.cups = self.root / "etc/cups/cups-files.conf"
        self.avahi = self.root / "etc/avahi/avahi-daemon.conf"
        settings = [
            (path, *rest)
            for path, (_, *rest) in zip((self.cups, self.avahi), printing.SETTINGS)
        ]
        for name, value in (("TOP", self.root), ("OWNER", os.getuid()), ("SETTINGS", settings)):
            patcher = mock.patch.object(printing, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = mock.patch.object(printing.subprocess, "run")
        self.run_mock = patcher.start()
        self.addCleanup(patcher.stop)

    def shipped(self, path, data, mode=0o644):
        path.parent.mkdir(parents=True)
        path.write_bytes(data)
        path.chmod(mode)

    def test_the_shipped_lines_are_replaced_once(self):
        self.shipped(self.cups, CUPS, 0o640)
        self.shipped(self.avahi, AVAHI)
        self.assertEqual(printing.main(["check"]), 1)
        printing.apply()
        self.assertEqual(self.cups.read_bytes(), b"User 209\nSystemGroup root\nPeerCred on\n")
        self.assertEqual(self.avahi.read_bytes(), b"[server]\nhost-name=computer\nuse-ipv4=yes\n")
        self.assertEqual(self.cups.stat().st_mode & 0o777, 0o640)
        self.assertEqual(printing.main(["check"]), 0)
        self.assertEqual(
            [call.args[0] for call in self.run_mock.call_args_list],
            [["systemctl", "try-restart", "cups.service"],
             ["systemctl", "try-restart", "avahi-daemon.service"]],
        )

    def test_an_admins_own_line_stays(self):
        self.shipped(self.cups, b"SystemGroup lpadmins\n")
        self.shipped(self.avahi, b"host-name=office\n")
        printing.apply()
        self.assertEqual(self.cups.read_bytes(), b"SystemGroup lpadmins\n")
        self.assertEqual(self.avahi.read_bytes(), b"host-name=office\n")

    def test_nothing_installed_is_nothing_pending(self):
        self.assertEqual(printing.main(["check"]), 0)

    def test_a_link_is_left_alone(self):
        target = self.root / "elsewhere"
        target.write_bytes(AVAHI)
        self.avahi.parent.mkdir(parents=True)
        self.avahi.symlink_to(target)
        printing.apply()
        self.assertEqual(target.read_bytes(), AVAHI)

    def test_a_folder_others_can_write_to_is_left_alone(self):
        self.shipped(self.avahi, AVAHI)
        self.avahi.parent.chmod(0o777)
        printing.apply()
        self.assertEqual(self.avahi.read_bytes(), AVAHI)


if __name__ == "__main__":
    unittest.main()
