"""root/etc/polkit-1/rules.d/50-mars-drivers.rules, run by Node against a stand-in for polkit: the
person at the seat may keep the driver on trial, an admin at the seat may try one again, and
every other unit, verb and caller is left to systemd's own answer."""

import json
import shutil
import subprocess
import unittest

import support

RULE = support.REPO / "root/etc/polkit-1/rules.d/50-mars-drivers.rules"
MANAGE_UNITS = "org.freedesktop.systemd1.manage-units"
KEEP, AGAIN = "mars-drivers-keep.service", "mars-drivers-again.service"
ADMIN = {"groups": ["alice", "wheel"], "active": True, "local": True}
NOT_ADMIN = {"groups": ["bob"], "active": True, "local": True}
RUNNER = r"""
const [rule, questions] = JSON.parse(require("fs").readFileSync(0, "utf8"));
const added = [];
const polkit = {Result: {YES: "yes", NOT_HANDLED: "asks"}, addRule: (f) => added.push(f)};
new Function("polkit", rule)(polkit);
console.log(JSON.stringify(questions.map(([id, details, who]) =>
  added[0]({id, lookup: (key) => details[key]},
           {...who, isInGroup: (group) => who.groups.includes(group)}))));
"""


@unittest.skipUnless(shutil.which("node"), "needs node to run polkit's JavaScript")
class DriversRule(unittest.TestCase):
    def answers(self, *questions):
        ran = subprocess.run(["node", "-e", RUNNER], input=json.dumps([RULE.read_text(), questions]),
                             capture_output=True, text=True, check=True, timeout=30)
        return json.loads(ran.stdout)

    def start(self, unit, who, verb="start", action=MANAGE_UNITS):
        return (action, {"unit": unit, "verb": verb}, who)

    def test_keep_is_for_the_person_at_the_seat_and_again_for_an_admin_there(self):
        self.assertEqual(self.answers(self.start(KEEP, NOT_ADMIN), self.start(KEEP, ADMIN), self.start(AGAIN, ADMIN),
                                      self.start(AGAIN, NOT_ADMIN)), ["yes", "yes", "yes", "asks"])

    def test_everything_else_asks(self):
        away = [{**ADMIN, "active": False}, {**ADMIN, "local": False}]
        questions = [self.start(unit, who) for unit in (KEEP, AGAIN) for who in away]
        questions += [self.start(unit, ADMIN, verb) for unit in (KEEP, AGAIN) for verb in ("stop", "restart", "")]
        questions += [self.start(unit, ADMIN) for unit in ("mars-drivers-boot.service", "mars-drivers-failed.service",
                                                          f"x{KEEP}", f"{AGAIN}.d", "")]
        questions.append(self.start(KEEP, ADMIN, action="org.freedesktop.systemd1.manage-unit-files"))
        self.assertEqual(set(self.answers(*questions)), {"asks"})


if __name__ == "__main__":
    unittest.main()
