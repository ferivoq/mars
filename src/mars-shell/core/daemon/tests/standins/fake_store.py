#!/usr/bin/env python3
"""A stand-in for `mars-store serve`: speaks core's child wire on stdin/stdout and serves the
Store's topics from a few made-up apps, so the Store window can be built and tested without a
catalog, pacman or the network. Nothing it answers touches the system.

  MARS_STORE_PROGRAM=.../fake_store.py mars-core --profile dev ...   a dev core starts it with the window
  python3 fake_store.py                                              reads child-wire lines by hand"""
import json, sys, time

BUILT = 1764374400
SHOT = {"url": "https://example.invalid/shot.png", "blurhash": "LEHV6nWB2yk8pyo0adR*.7kCMdnj"}


def row(id, name, summary, package, source="repo", state="available", desktop=None, version=None, glyph="󰀻"):
    out = {"id": id, "name": name, "summary": summary, "icon": "", "glyph": glyph, "package": package,
           "source": source, "extension": package.startswith("mars-ext-"), "desktop": desktop, "state": state}
    if version:
        out["version"] = version
    return out


APPS = [
    row("org.inkscape.Inkscape", "Inkscape", "Draw vector pictures", "inkscape"),
    row("org.kde.krita", "Krita", "Paint and sketch", "krita"),
    row("org.blender.Blender", "Blender", "Model, animate and render in 3D", "blender",
        state="installed", desktop="blender.desktop", version="4.5.1"),
    row("com.obsproject.Studio", "OBS Studio", "Record and stream your screen", "obs-studio",
        state="update", desktop="com.obsproject.Studio.desktop", version="31.0.2"),
    row("org.localsend.localsend_app", "LocalSend", "Share files with nearby devices", "localsend-bin",
        source="aur"),
    row("com.spotify.Client", "Spotify", "Listen to music and podcasts", "spotify", source="aur"),
    row("io.mpv.Mpv", "mpv", "Play videos and music", "mpv", state="installed",
        desktop="mpv.desktop", version="0.40.0"),
    row("pkg:ripgrep", "ripgrep", "Search file contents fast", "ripgrep"),
    row("pkg:mars-ext-claude", "mars-ext-claude", "Claude Code sessions in the bar", "mars-ext-claude"),
]
BY_ID = {app["id"]: app for app in APPS}
MAINTAINERS = {"localsend-bin": "Alice", "spotify": "Bob"}
CATEGORIES = [
    {"id": "graphics", "name": "Graphics", "glyph": "󰏘",
     "chips": [{"id": "drawing", "name": "Drawing"}, {"id": "3d", "name": "3D"}]},
    {"id": "audio-video", "name": "Audio & Video", "glyph": "󰕧", "chips": []},
    {"id": "internet", "name": "Internet", "glyph": "󰖟", "chips": []},
]
IN_CATEGORY = {
    "graphics": ["org.inkscape.Inkscape", "org.kde.krita", "org.blender.Blender"],
    "graphics/drawing": ["org.inkscape.Inkscape", "org.kde.krita"],
    "graphics/3d": ["org.blender.Blender"],
    "audio-video": ["com.obsproject.Studio", "io.mpv.Mpv", "com.spotify.Client"],
    "internet": ["org.localsend.localsend_app"],
}


def card(id, colour):
    app = BY_ID[id]
    return {"app": id, "name": app["name"], "summary": app["summary"], "icon": "", "colour": colour,
            "shot": SHOT, "state": app["state"], "desktop": app["desktop"], "extension": app["extension"]}


def today():
    return {"date": time.strftime("%Y-%m-%d"), "day": card("org.kde.krita", "#3b6fd4"),
            "week": [card("com.obsproject.Studio", "#302e31"), card("org.localsend.localsend_app", "#0f8577")],
            "lists": [{"title": "Make something", "rows": [BY_ID[id] for id in IN_CATEGORY["graphics"]]}],
            "recent": [dict(BY_ID[id], version="1.0") for id in list(BY_ID)[:6]]}


SYSTEM_UPDATES = [
    {"id": "glib2", "name": "glib2", "from": "2.86.1-1", "to": "2.86.2-1"},
    {"id": "libpng", "name": "libpng", "from": "1.6.50-1", "to": "1.6.51-1"},
    {"id": "openssl", "name": "openssl", "from": "3.6.0-1", "to": "3.6.0-2"},
]


def installed_rows():
    rows = [dict(app, to="31.1.0") for app in APPS if app["state"] == "update"]
    rows += [aur_app(update, state="update", to=update["to"], aur=True, mark=update["mark"]) for update in AUR_UPDATES]
    rows += [dict(app, size=120_000_000) for app in APPS if app["state"] in ("installed", "update")]
    rows += [aur_app(update, state="update", size=40_000_000) for update in AUR_UPDATES]
    return rows


def pkgbuild(name, old, new, *more, cut=0):
    return {"name": "PKGBUILD", "state": "changed", "cut": cut,
            "lines": ["@@ -1,3 +1,3 @@", f" pkgname={name}", f"-pkgver={old}", f"+pkgver={new}", " pkgrel=1", *more]}


LIBTIDE_FILES = [pkgbuild("libtide", "3.1", "3.2")]
AUR_UPDATES = [
    {"base": "libtide", "id": "pkg:libtide", "name": "libtide", "packages": ["libtide"],
     "from": "3.1-1", "to": "3.2-1", "maintainer": "Charlie", "commit": "4" * 40, "mark": None,
     "selected": True, "builds": True, "minutes": 2, "files": LIBTIDE_FILES, "needs": [], "also_builds": []},
    {"base": "notekeep-bin", "id": "pkg:notekeep-bin", "name": "Notekeep", "packages": ["notekeep-bin"],
     "from": "2.4.0-1", "to": "2.4.1-1", "maintainer": "Alice", "commit": "1" * 40, "mark": None,
     "selected": True, "builds": False, "minutes": None,
     "files": [pkgbuild("notekeep-bin", "2.4.0", "2.4.1")], "needs": [], "also_builds": []},
    {"base": "papercrane", "id": "pkg:papercrane", "name": "Papercrane", "packages": ["papercrane"],
     "from": "1.8.0-1", "to": "1.9.0-1", "maintainer": "Bob", "commit": "2" * 40, "mark": "Build script changed",
     "selected": False, "builds": True, "minutes": 8, "needs": [], "also_builds": [],
     "files": [pkgbuild("papercrane", "1.8.0", "1.9.0", "@@ -14,3 +14,4 @@", " build() {", "-  make",
                        "+  ./configure --with-ink", "+  make all", " }", cut=120)]},
    {"base": "tidechart", "id": "pkg:tidechart", "name": "Tidechart", "packages": ["tidechart"],
     "from": "0.9.2-1", "to": "0.9.3-1", "maintainer": None, "commit": "3" * 40, "mark": "New install script",
     "selected": False, "builds": True, "minutes": 5,
     "files": [pkgbuild("tidechart", "0.9.2", "0.9.3", "+install=tidechart.install"),
               {"name": "tidechart.install", "state": "added", "cut": 0,
                "lines": ["+post_install() {", "+  systemctl enable tidechart.service", "+}"]}],
     "needs": ["libtide"],
     "also_builds": [
         {"base": "libtide", "packages": ["libtide"], "to": "3.2-1", "maintainer": "Charlie", "commit": "4" * 40,
          "update": True, "files": LIBTIDE_FILES},
         {"base": "libmoon", "packages": ["libmoon"], "to": "1.0-1", "maintainer": "Alice", "commit": "5" * 40,
          "update": False, "files": [{"name": "PKGBUILD", "state": "whole", "cut": 0,
                                      "lines": ["+pkgname=libmoon", "+pkgver=1.0", "+pkgrel=1"]}]}]},
]


def aur_app(update, **more):
    return dict(row(update["id"], update["name"], "Made up, from the AUR", update["base"], source="aur",
                    version=update["from"]), **more)


def built(update, package):
    return {"package": package["base"], "base": package["base"], "maintainer": package["maintainer"],
            "commit": package["commit"], "builds": update["builds"], "minutes": update["minutes"]}


def update_all(id, bases=None):
    """The plan before the AUR was checked, or (with bases, even none) after it with those chosen."""
    chosen = [update for update in AUR_UPDATES if update["base"] in (bases or [])]
    new = [(update, also) for update in chosen for also in update["also_builds"] if not also["update"]]
    repo = {"name": "obs-studio", "from": "31.0.2", "to": "31.1.0", "source": "repo", "reason": "update",
            "download": 96_000_000, "installed_delta": 1_000_000}
    tools = [{"name": "cmake", "from": None, "to": "4.0-1", "source": "repo", "reason": "build_tool",
              "download": 12_000_000, "installed_delta": 60_000_000}] if any(update["builds"] for update in chosen) else []
    rows = [repo] + tools
    rows += [{"name": also["base"], "from": None, "to": also["to"], "source": "aur", "reason": "dependency",
              "download": 0, "installed_delta": 0} for _, also in new]
    rows += [{"name": update["base"], "from": update["from"], "to": update["to"], "source": "aur",
              "reason": "update", "download": 0, "installed_delta": 0} for update in chosen]
    checking = bases is None
    return {"id": id, "kind": "update_all", "title": "Update all", "apps": [], "packages": rows,
            "ends_holds": False, "held": None, "replaces": [], "services": {"start": [], "join": []},
            "download": sum(row["download"] for row in rows),
            "installed_delta": sum(row["installed_delta"] for row in rows),
            "free": 50_000_000_000, "enough_space": True, "restart": False, "system_first": None,
            "aur": [built(update, also) for update, also in new] + [built(update, update) for update in chosen],
            "first_aur": [{"package": also["base"], "maintainer": also["maintainer"]} for _, also in new],
            "aur_updates": [] if checking else AUR_UPDATES, "aur_unread": [] if checking else ["quillpad"],
            "aur_checked": True, "aur_checking": checking, "aur_chosen": [update["base"] for update in chosen],
            "news": [], "news_checked": True, "pacnew": 0}


def choice_problem(bases):
    offered = {update["base"]: update for update in AUR_UPDATES}
    if not isinstance(bases, list) or not set(bases) <= set(offered):
        return "That isn't in this list of updates. Close it, then choose Update all again."
    for base in bases:
        missing = [needed for needed in offered[base]["needs"] if needed not in bases]
        if missing:
            return (f"{offered[base]['name']} can't be updated without {', '.join(missing)}. "
                    "Select them together, or leave both out.")
    return None


def page(id):
    app = BY_ID.get(id)
    if app is None:
        return {"ready": True, "id": id, "missing": True}
    aur = app["source"] == "aur"
    subtitle = "AUR · ready-made" if app["package"].endswith("-bin") else ("AUR · builds on this computer, about 8 min" if aur else ("Mars" if app["extension"] else "Arch Linux"))
    label = {"available": "Install", "installed": "Open", "update": "Update"}[app["state"]]
    return {"ready": True, "id": id, "name": app["name"], "summary": app["summary"], "icon": "",
            "colour": "#3b6fd4", "kind": "bare" if id.startswith("pkg:") else "rich",
            "package": app["package"], "source": app["source"], "extension": app["extension"], "glyph": app["glyph"], "state": app["state"], "desktop": app["desktop"],
            "button": {"label": label, "subtitle": subtitle, "disabled": None},
            "installed": {"version": app["version"], "size": 120_000_000} if "version" in app else None,
            "removable": app["state"] != "available", "part_of_mars": app["package"] == "mpv",
            "description": [f"{app['name']} is a made-up page for building the Store."],
            "shots": [dict(SHOT, w=1280, h=800)], "releases": [{"version": "1.0", "date": "2026-11-01", "text": "First release."}],
            "variants": [], "info": [{"label": "Licence", "value": "GPL 3.0 or later"}],
            "aur": {"maintainer": MAINTAINERS.get(app["package"], "Charlie"), "out_of_date": False, "votes": 512} if aur else None,
            "live": "done"}


class Wire:
    def __init__(self):
        self.follow = None
        self.plans_made = 0
        self.update_plans = set()

    def write(self, message):
        sys.stdout.write(json.dumps(message) + "\n")
        sys.stdout.flush()

    def next_plan(self):
        self.plans_made += 1
        return f"plan-{self.plans_made}"

    def next_update_plan(self):
        id = self.next_plan()
        self.update_plans.add(id)
        return id

    def note(self, topic, **value):
        if self.follow is not None:
            self.write({"id": self.follow, "note": dict(topic=topic, **value)})

    def followed(self, id):
        self.follow = id
        self.note("store", snap={"backend": "ready", "online": True, "catalog": {"ready": True, "built": BUILT},
                                 "other_pm": False, "half_done": False, "news_blocking": False})
        self.note("store.categories", snap={"items": CATEGORIES})
        self.note("store.today", snap=today())
        self.note("store.recent", list=[dict(app, version="1.0") for app in APPS])
        self.note("store.extensions", list=[app for app in APPS if app["extension"]])
        self.note("store.installed", snap={"count": 7,
                                           "updates": {"count": 5 + len(SYSTEM_UPDATES), "apps": 5, "aur": 4, "system": len(SYSTEM_UPDATES),
                                                       "bytes": 96_000_000, "restart": False},
                                           "summary": f"{5 + len(SYSTEM_UPDATES)} updates · 96 MB · no restart needed",
                                           "firmware": {"state": "ready", "count": 0, "checked": None,
                                                        "last_result": None, "maker_note": None}})
        self.note("store.installed.rows", list=installed_rows())
        self.note("store.installed.system", list=SYSTEM_UPDATES)
        self.note("store.installed.firmware", list=[])
        self.note("store.job", snap={})

    def opened(self, topic):
        family, _, arg = topic.partition("/")
        if family == "store.category":
            self.note(topic, list=[BY_ID[id] for id in IN_CATEGORY.get(arg, [])])
        elif family == "store.app":
            self.note(topic, snap=page(arg))

    def queried(self, args):
        text = str(args.get("text", "")).lower()
        found = [app for app in APPS if text and text in (app["name"] + " " + app["summary"]).lower()]
        self.note("store.results", snap={"gen": args.get("gen", 0), "text": args.get("text", ""),
                                         "apps": [app for app in found if not app["id"].startswith("pkg:")],
                                         "packages": [app for app in found if app["id"].startswith("pkg:")],
                                         "more": False})

    def answer(self, id, op, args):
        if op == "follow":
            return self.followed(id)
        if op == "open":
            self.opened(args.get("topic", ""))
        elif op == "query":
            self.queried(args)
        elif op == "plan" and args.get("kind") == "update_all":
            return self.write({"id": id, "done": {"plan": update_all(self.next_update_plan())}})
        elif op == "check_aur":
            return self.write({"id": id, "done": {"plan": update_all(self.next_update_plan(), [])}})
        elif op == "choose_aur":
            bases = args.get("bases")
            problem = choice_problem(bases)
            if problem is not None:
                return self.write({"id": id, "failed": {"code": "bad_request", "msg": problem}})
            return self.write({"id": id, "done": {"plan": update_all(self.next_update_plan(), bases)}})
        elif op == "plan":
            app = BY_ID.get(args.get("id"), APPS[0])
            return self.write({"id": id, "done": {"plan": {"id": self.next_plan(), "kind": args.get("kind", "install"),
                                                           "title": f"Install {app['name']}",
                                                           "packages": [{"name": app["package"], "to": "1.0", "source": app["source"],
                                                                         "reason": "target", "download": 30_000_000, "installed_delta": 90_000_000}],
                                                           "download": 30_000_000, "installed_delta": 90_000_000, "free": 50_000_000_000,
                                                           "enough_space": True, "restart": False, "system_first": None,
                                                           "aur": [], "first_aur": [], "aur_updates": [], "aur_unread": [],
                                                           "aur_checked": True, "aur_checking": False, "aur_chosen": [],
                                                           "news": [], "pacnew": 0}}})
        elif op == "run":
            shown = {"kind": "install", "title": "Installing", "stage": "download", "step": None, "fraction": 0.4}
            if args.get("plan") in self.update_plans:
                shown = {"kind": "update_all", "title": "Update all", "stage": "build", "fraction": 0.5,
                         "step": {"n": 2, "of": 3, "package": "Tidechart"}}
            self.note("store.job", snap={"id": "job-1", **shown, "apps": [], "bytes_done": 12_000_000,
                                         "bytes_total": 30_000_000, "cancellable": True, "outcome": None, "error": None,
                                         "started": int(time.time()), "ended": None})
            return self.write({"id": id, "done": {"job": "job-1"}})
        elif op in ("cancel", "dismiss"):
            self.note("store.job", snap={})
        elif op == "script":
            return self.write({"id": id, "done": {"commit": "0123abc", "files": [{"name": "PKGBUILD", "text": "pkgname=demo\n"}]}})
        elif op == "shot":
            return self.write({"id": id, "failed": {"code": "not_found", "msg": "The stand-in keeps no pictures."}})
        elif op not in ("close", "news_read", "catalog", "network", "watch_firmware", "watch_aur"):
            return self.write({"id": id, "failed": {"code": "bad_request", "msg": f"no op {op}"}})
        self.write({"id": id, "done": {}})


def main():
    wire = Wire()
    for line in sys.stdin:
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if "tell" in message or "id" not in message:
            continue
        wire.answer(message["id"], message.get("op", ""), message.get("args") or {})


if __name__ == "__main__":
    main()
