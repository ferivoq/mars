import os
import shutil
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

import support

printing = support.load("printing")

CUPS = b"User 209\nSystemGroup sys root wheel\nPeerCred on\n"
CUPSD = b"Browsing Yes\nWebInterface Yes\nIdleExitTimeout 60\n"
AVAHI = b"[server]\n#host-name=foo\nuse-ipv4=yes\n"


class Printing(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.root)
        self.addCleanup(os.umask, os.umask(0o022))
        self.cups = self.root / "etc/cups/cups-files.conf"
        self.cupsd = self.root / "etc/cups/cupsd.conf"
        self.avahi = self.root / "etc/avahi/avahi-daemon.conf"
        settings = [
            (path, *rest)
            for path, (_, *rest) in zip((self.cups, self.cupsd, self.avahi), printing.SETTINGS)
        ]
        self.unit = self.root / "usr/avahi-daemon.service"
        self.alias = self.root / "dbus-org.freedesktop.Avahi.service"
        self.socket_on = self.root / "avahi-daemon.socket"
        for name, value in (
            ("TOP", self.root),
            ("OWNER", os.getuid()),
            ("SETTINGS", settings),
            ("AVAHI_UNIT", self.unit),
            ("BUS_ALIAS", self.alias),
            ("SOCKET_ON", self.socket_on),
        ):
            patcher = mock.patch.object(printing, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = mock.patch.object(printing.subprocess, "run")
        self.run_mock = patcher.start()
        self.addCleanup(patcher.stop)

    def shipped(self, path, data, mode=0o644):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        path.chmod(mode)

    def test_the_shipped_lines_are_replaced_once(self):
        self.shipped(self.cups, CUPS, 0o640)
        self.shipped(self.cupsd, CUPSD, 0o640)
        self.shipped(self.avahi, AVAHI)
        self.assertEqual(printing.main(["check"]), 1)
        printing.apply()
        self.assertEqual(self.cups.read_bytes(), b"User 209\nSystemGroup root\nPeerCred on\n")
        self.assertEqual(self.cupsd.read_bytes(), CUPSD.replace(b"Interface Yes", b"Interface No"))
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

    def test_dbus_can_start_avahi_once_it_is_installed(self):
        self.shipped(self.unit, b"[Service]\n")
        self.socket_on.symlink_to("/dev/null")
        self.assertEqual(printing.main(["check"]), 1)
        printing.apply()
        self.assertEqual(self.alias.readlink(), self.unit)
        self.assertEqual(printing.main(["check"]), 0)
        self.assertEqual(
            [call.args[0] for call in self.run_mock.call_args_list],
            [["systemctl", "daemon-reload"]],
        )

    def test_avahi_turned_off_stays_off(self):
        self.shipped(self.unit, b"[Service]\n")
        self.assertEqual(printing.main(["check"]), 0)
        printing.apply()
        self.assertFalse(os.path.lexists(self.alias))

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


class Queues(unittest.TestCase):
    def setUp(self):
        lock = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, lock)
        patcher = mock.patch.object(printing, "LOCK", lock)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.there = ""
        self.unreachable = None
        self.leaves_behind = ""
        self.added = mock.Mock(returncode=0, stderr="")
        patcher = mock.patch.object(printing.subprocess, "run", side_effect=self.answer)
        self.run_mock = patcher.start()
        self.addCleanup(patcher.stop)

    def answer(self, command, **_):
        if command[0] == printing.LPSTAT:
            if isinstance(self.unreachable, Exception):
                raise self.unreachable
            stderr = self.unreachable or ("" if self.there else printing.NO_QUEUES + "\n")
            return mock.Mock(stdout=self.there, stderr=stderr, returncode=1 if stderr else 0)
        if command[1] == "-x":
            return mock.Mock(returncode=0, stderr="")
        self.there += self.leaves_behind
        if isinstance(self.added, Exception):
            raise self.added
        return self.added

    def ran(self):
        commands = [call.args[0] for call in self.run_mock.call_args_list]
        return [command[1:] for command in commands if command[0] == printing.LPADMIN]

    def added_as(self):
        return [(args[1], args[3], args[5]) for args in self.ran()]

    def test_an_address_becomes_a_driverless_queue(self):
        self.assertEqual(printing.main(["add", "printer.example.org"]), 0)
        self.assertEqual(self.ran(), [
            ["-p", "printer_example_org", "-D", "printer.example.org",
             "-v", "ipp://printer.example.org/ipp/print", "-m", "everywhere",
             "-o", "printer-error-policy=retry-current-job", "-E"],
        ])

    def test_two_printers_of_one_server_are_told_apart(self):
        for address in ("ipps://[fd00::1]:631/ipp/colour", "print_server/printers/mono"):
            self.assertEqual(printing.main(["add", address]), 0)
        self.assertEqual(self.added_as(), [
            ("fd00_1_631_ipp_colour", "[fd00::1]:631/ipp/colour",
             "ipps://[fd00::1]:631/ipp/colour"),
            ("print_server_printers_mono", "print_server/printers/mono",
             "ipp://print_server/printers/mono"),
        ])

    def test_a_queue_that_is_there_is_never_named_again(self):
        self.there = ("device for A_B: ipp://a.b/ipp/print\n"
                      "device for a_b_2: ipp://elsewhere/ipp/print\n")
        self.assertEqual(printing.main(["add", "a.b"]), printing.REFUSED)
        self.assertEqual(self.ran(), [])
        self.assertEqual(printing.main(["add", "a-b"]), 0)
        self.assertEqual(self.added_as(), [("a_b_3", "a-b", "ipp://a-b/ipp/print")])

    def test_nothing_is_added_while_cups_doesnt_say_what_is_there(self):
        for self.unreachable in ("lpstat: Scheduler is not running.\n",
                                 printing.subprocess.TimeoutExpired("lpstat", 90)):
            self.assertEqual(printing.main(["add", "printer.example.org"]), printing.REFUSED)
        self.assertEqual(self.ran(), [])

    def test_a_silent_printers_new_queue_is_taken_away_again(self):
        self.there = "device for a_b: ipp://elsewhere/ipp/print\n"
        self.leaves_behind = "device for a_b_2: ipp://a.b/ipp/print\n"
        self.added = printing.subprocess.TimeoutExpired("lpadmin", 90)
        self.assertEqual(printing.main(["add", "a.b"]), printing.REFUSED)
        self.assertEqual(self.ran()[1:], [["-x", "a_b_2"]])

    def test_adds_take_turns(self):
        with printing.locked(printing.LOCK):
            other = threading.Thread(target=printing.main, args=(["add", "a.b"],))
            other.start()
            other.join(0.2)
            self.assertEqual(self.run_mock.call_args_list, [])
        other.join()
        self.assertEqual(self.added_as(), [("a_b", "a.b", "ipp://a.b/ipp/print")])

    def test_anything_but_a_network_printers_address_is_refused(self):
        for address in ("", "-x", "file:///etc/shadow", "socket://printer", "ipp://a@b/ipp",
                        "host/../x y", "[::]", "[1:2]", "printer:0", "printer:99999",
                        "printer;reboot", "printer\n-v", "ipp://printer/?a=b"):
            with self.subTest(address=address):
                self.assertEqual(printing.main(["add", address]), printing.REFUSED)
        self.assertEqual(self.ran(), [])

    def test_only_a_queues_name_is_removed(self):
        for name in ("-h", "--help", "a b", "a/b", "#1", "", "a\n", "a\x7f"):
            with self.subTest(name=name):
                self.assertEqual(printing.main(["remove", name]), printing.REFUSED)
        self.assertEqual(self.ran(), [])
        for name in ("printer_example_org", "HP+x", "Büro"):
            self.assertEqual(printing.main(["remove", name]), 0)
            self.assertEqual(self.ran()[-1], ["-x", name])

    def test_a_printer_that_doesnt_answer_is_refused(self):
        for self.added in (mock.Mock(returncode=1, stderr="lpadmin: no answer\n"),
                           printing.subprocess.TimeoutExpired("lpadmin", 90)):
            self.assertEqual(printing.main(["add", "printer.example.org"]), printing.REFUSED)


if __name__ == "__main__":
    unittest.main()
