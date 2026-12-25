import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "mars/.local/share/mars/bin/mars-game"
NVIDIA = {"vendor": "0x10de", "device": "0x28e0", "driver": "nvidia", "boot_vga": "0"}
INTEL = {"vendor": "0x8086", "device": "0x7d51", "driver": "i915", "boot_vga": "1"}
AMD = {"vendor": "0x1002", "device": "0x744c", "driver": "amdgpu", "boot_vga": "0"}
AMD_BUILT_IN = {"vendor": "0x1002", "device": "0x15bf", "driver": "amdgpu", "boot_vga": "1"}


class Machine(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name)
        self.sysroot = self.home / "sys-root"
        self.nvidias_libraries = self.sysroot / "usr/share/glvnd/egl_vendor.d/10_nvidia.json"
        self.programs = self.home / "programs"
        self.programs.mkdir()
        self.config = self.home / ".config"
        self.program("python3", f'exec {os.path.realpath("/usr/bin/python3")} "$@"')
        self.program("game", "exec /usr/bin/env")

    def program(self, name, body):
        path = self.programs / name
        path.write_text(f"#!/bin/sh\n{body}\n")
        path.chmod(0o755)

    def with_mangohud(self):
        self.program("mangohud", 'WRAPPED=1 exec "$@"')

    def settings(self, text):
        (self.config / "mars").mkdir(parents=True, exist_ok=True)
        (self.config / "mars/settings.toml").write_text(text)

    def players_mangohud(self, text, name="MangoHud.conf"):
        (self.config / "MangoHud").mkdir(parents=True, exist_ok=True)
        (self.config / "MangoHud" / name).write_text(text)

    def laptop(self, *chips, chassis="10"):
        dmi = self.sysroot / "sys/class/dmi/id"
        dmi.mkdir(parents=True)
        (dmi / "chassis_type").write_text(f"{chassis}\n")
        for slot, chip in enumerate(chips):
            device = self.sysroot / f"sys/bus/pci/devices/0000:0{slot}:00.0"
            device.mkdir(parents=True)
            for name in ("vendor", "device", "boot_vga"):
                (device / name).write_text(f"{chip[name]}\n")
            (device / "class").write_text("0x030000\n")
            (device / "driver").symlink_to(f"/nowhere/drivers/{chip['driver']}")
            (device / f"drm/renderD{128 + slot}").mkdir(parents=True)
        self.nvidias_libraries.parent.mkdir(parents=True)
        self.nvidias_libraries.touch()

    def nvidia_card(self, model, version):
        card = self.sysroot / "proc/driver/nvidia/gpus/0000:01:00.0"
        card.mkdir(parents=True)
        (card / "information").write_text(f"Model: \t\t {model}\nIRQ: 194\n")
        (card.parents[1] / "version").write_text(
            f"NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  {version}  Release Build\n"
        )

    def ran(self, *arguments, app="70", **more):
        environment = {
            "HOME": str(self.home),
            "PATH": str(self.programs),
            "XDG_RUNTIME_DIR": str(self.home / "run"),
            "MARS_SYSROOT": str(self.sysroot),
            "SteamAppId": app,
            **more,
        }
        return subprocess.run(
            [SCRIPT, *arguments], env=environment, capture_output=True, text=True, check=False
        )

    def started(self, *arguments, **more):
        ran = self.ran("game", *arguments, **more)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(ran.stderr, "")
        return dict(line.split("=", 1) for line in ran.stdout.splitlines())

    def machine(self):
        return json.loads(self.ran("--machine").stdout)

    def record(self, app="70"):
        return json.loads((self.home / f"run/mars/games/{app}.json").read_text())

    def hud(self, app="70"):
        return (self.home / f".local/state/mars/games/{app}.conf").read_text().splitlines()


class WhatIsChosen(Machine):
    def test_with_nothing_chosen_the_game_starts_as_it_would_without(self):
        self.with_mangohud()
        around = self.started()
        self.assertFalse([name for name in around if name.startswith(("WINE", "MANGOHUD", "DRI"))])
        self.assertNotIn("WRAPPED", around)
        self.assertFalse(self.record()["live"])

    def test_a_game_keeps_its_own_and_follows_every_game_for_the_rest(self):
        self.settings(
            '[game_mode]\nupscale = "balanced"\nframe_limit = 60\n'
            '[game_mode.games.70]\nupscale = "off"\n'
        )
        self.assertNotIn("WINE_FULLSCREEN_FSR", self.started())
        self.assertEqual(self.record()["picture"]["frame_limit"], 60)
        self.assertEqual(self.started(app="80")["WINE_FULLSCREEN_FSR_MODE"], "quality")

    def test_the_switches_from_before_the_levels_still_count(self):
        for scale, mode in ((0.77, "ultra"), (0.67, "quality"), (0.5, "performance")):
            self.settings(f"[game_mode]\nupscale = true\nrender_scale = {scale}\noverlay = true\n")
            self.assertEqual(self.started()["WINE_FULLSCREEN_FSR_MODE"], mode)
            self.assertEqual(self.record()["picture"]["overlay"], "all_stats")

    def test_settings_that_cannot_be_read_count_as_nothing_chosen(self):
        for broken in (
            "[game_mode",
            "game_mode = 3\n",
            '[game_mode]\nframe_limit = "60"\nupscale = 4\ngames = 3\n',
            "[game_mode.games]\n70 = 3\n",
        ):
            self.settings(broken)
            self.assertNotIn("WINE_FULLSCREEN_FSR", self.started(), broken)

    def test_what_the_player_set_by_hand_is_kept(self):
        self.settings('[game_mode]\nupscale = "quality"\n')
        around = self.started(WINE_FULLSCREEN_FSR_MODE="balanced")
        self.assertEqual(around["WINE_FULLSCREEN_FSR_MODE"], "balanced")

    def test_a_game_starts_even_when_its_record_cannot_be_written(self):
        (self.home / "run").write_text("a file where the folder should be")
        ran = self.ran("game")
        self.assertEqual(ran.returncode, 0)
        self.assertIn("SteamAppId=70", ran.stdout)
        self.assertIn("starting without the settings", ran.stderr)

    def test_a_program_that_is_not_there_is_named(self):
        ran = self.ran("no-such-game")
        self.assertEqual(ran.returncode, 127)
        self.assertIn("no-such-game", ran.stderr)

    def test_a_name_that_is_no_app_id_never_becomes_a_file_name(self):
        self.started(app="../../elsewhere")
        self.assertEqual(self.record("0")["picture"]["frame_limit"], 0)


class FrameLimitAndOverlay(Machine):
    PLAYERS = "gpu_stats\nposition=top-right\nautostart_log=1 # mine\nfps_limit=144\n"

    def setUp(self):
        super().setUp()
        self.with_mangohud()

    def test_a_limit_alone_draws_nothing_and_never_logs(self):
        self.players_mangohud(self.PLAYERS)
        self.settings("[game_mode]\nframe_limit = 60\n")
        around = self.started()
        self.assertEqual(around["WRAPPED"], "1")
        hud = self.hud()
        self.assertEqual(around["MANGOHUD_CONFIGFILE"], str(self.home / ".local/state/mars/games/70.conf"))
        self.assertEqual(hud[:3], ["position=top-right", "fps_limit=144", "fps_only"])
        self.assertEqual(hud[4:], ["no_display", "fps_limit=60"])

    def test_all_stats_is_the_players_own_overlay(self):
        self.players_mangohud(self.PLAYERS)
        self.settings('[game_mode]\noverlay = "all_stats"\n')
        self.started()
        self.assertEqual(self.hud()[:-1], self.PLAYERS.splitlines())

    def test_the_frame_rate_alone_keeps_only_the_players_look(self):
        self.players_mangohud(self.PLAYERS)
        self.settings('[game_mode]\noverlay = "frame_rate"\n')
        self.started()
        self.assertEqual(self.hud()[:-1], ["position=top-right", "fps_limit=144", "fps_only"])

    def test_the_config_of_that_one_game_comes_before_the_general_one(self):
        self.players_mangohud("position=top-left\n")
        self.players_mangohud("position=bottom-left\n", "wine-Racer.conf")
        self.settings("[game_mode]\nframe_limit = 30\n")
        self.started("proton", "/games/Racer.exe")
        self.assertIn("position=bottom-left", self.hud())
        self.started("proton", "/games/Other.exe")
        self.assertIn("position=top-left", self.hud())

    def test_the_program_is_what_follows_steams_own_wrappers(self):
        self.players_mangohud("position=top-left\n")
        self.players_mangohud("position=bottom-left\n", "boats.conf")
        self.players_mangohud("position=bottom-right\n", "game.conf")
        self.settings("[game_mode]\nframe_limit = 30\n")
        self.started("SteamLaunch", "--", "wrapper", "--", "/games/boats", "-novid")
        self.assertIn("position=bottom-left", self.hud())
        self.started("--")
        self.assertIn("position=bottom-right", self.hud())

    def test_a_config_beside_the_game_comes_before_the_general_one(self):
        self.players_mangohud("position=top-left\n")
        beside = self.home / "Racer"
        beside.mkdir()
        (beside / "MangoHud.conf").write_text("position=bottom-right\n")
        self.settings("[game_mode]\nframe_limit = 30\n")
        self.started("proton", str(beside / "Racer.exe"))
        self.assertIn("position=bottom-right", self.hud())

    def test_the_frame_rate_alone_keeps_how_the_player_logs_but_never_starts_it(self):
        self.players_mangohud("toggle_logging=F2\nlog_duration=30\nautostart_log=1\naf=16\n")
        self.settings('[game_mode]\noverlay = "frame_rate"\n')
        self.started()
        self.assertEqual(self.hud()[:3], ["toggle_logging=F2", "log_duration=30", "af=16"])
        self.assertNotIn("autostart_log=1", self.hud())

    def test_options_typed_into_steam_are_left_alone_when_nothing_could_be_written(self):
        (self.home / ".local").write_text("a file where the folder should be")
        self.settings("[game_mode]\nframe_limit = 60\n")
        ran = self.ran("game", MANGOHUD_CONFIG="cpu_temp")
        self.assertIn("starting without the settings", ran.stderr)
        self.assertIn("MANGOHUD_CONFIG=cpu_temp\n", ran.stdout)

    def test_options_typed_into_steam_still_count(self):
        self.players_mangohud(self.PLAYERS)
        self.settings('[game_mode]\noverlay = "all_stats"\nframe_limit = 60\n')
        around = self.started(MANGOHUD_CONFIG="cpu_temp,position=middle-left")
        self.assertNotIn("MANGOHUD_CONFIG", around)
        self.assertEqual(self.hud()[:2], ["cpu_temp", "position=middle-left"])
        self.started(MANGOHUD_CONFIG="read_cfg,cpu_temp")
        self.assertEqual(self.hud()[:5], [*self.PLAYERS.splitlines(), "cpu_temp"])

    def test_a_running_game_gets_its_changes_in_the_same_file(self):
        self.settings('[game_mode]\nframe_limit = 60\noverlay = "all_stats"\n')
        self.started()
        file = self.home / ".local/state/mars/games/70.conf"
        before = file.stat().st_ino
        self.settings('[game_mode]\n[game_mode.games.70]\noverlay = "frame_rate"\n')
        self.assertEqual(self.ran("--refresh", "70").returncode, 0)
        self.assertEqual(file.stat().st_ino, before)
        self.assertEqual(self.hud(), ["fps_only", "# Added by mars-game from Settings > Play"])

    def test_a_game_started_with_neither_has_nothing_to_refresh(self):
        self.started()
        self.settings("[game_mode]\nframe_limit = 60\n")
        self.assertEqual(self.ran("--refresh", "70").returncode, 0)
        self.assertEqual(self.ran("--refresh", "80").returncode, 0)
        self.assertFalse((self.home / ".local/state/mars/games").exists())

    def test_without_mangohud_the_game_starts_without_it(self):
        (self.programs / "mangohud").unlink()
        self.settings("[game_mode]\nframe_limit = 60\n")
        self.assertNotIn("MANGOHUD_CONFIGFILE", self.started())
        self.assertFalse(self.record()["live"])


class Graphics(Machine):
    def test_a_laptop_with_an_nvidia_card_uses_it_unless_told_otherwise(self):
        self.laptop(INTEL, NVIDIA)
        icds = self.sysroot / "usr/share/vulkan/icd.d"
        icds.mkdir(parents=True)
        for name in ("intel_icd.json", "intel_icd.i686.json", "nvidia_icd.json"):
            (icds / name).write_text("{}")
        self.assertEqual(
            self.machine()["chips"],
            [{"key": "dedicated", "name": "NVIDIA"}, {"key": "built_in", "name": "Intel"}],
        )
        around = self.started()
        self.assertEqual(around["__NV_PRIME_RENDER_OFFLOAD"], "1")
        self.assertNotIn("DRI_PRIME", around)
        self.settings('[game_mode]\ngraphics_chip = "built_in"\n')
        around = self.started()
        self.assertEqual(around["DRI_PRIME"], "8086:7d51!")
        self.assertEqual(
            around["VK_DRIVER_FILES"], f"{icds}/intel_icd.i686.json:{icds}/intel_icd.json"
        )
        self.assertNotIn("__NV_PRIME_RENDER_OFFLOAD", around)

    def test_an_nvidia_card_on_the_open_driver_is_chosen_the_open_way(self):
        self.laptop(INTEL, {**NVIDIA, "driver": "nouveau"})
        around = self.started()
        self.assertEqual(around["DRI_PRIME"], "10de:28e0!")
        self.assertNotIn("__NV_PRIME_RENDER_OFFLOAD", around)
        self.assertNotIn("VK_DRIVER_FILES", around)

    def test_a_chip_picked_in_the_launch_options_is_kept(self):
        self.laptop(INTEL, NVIDIA)
        around = self.started(DRI_PRIME="0")
        self.assertEqual(around["DRI_PRIME"], "0")
        self.assertNotIn("__NV_PRIME_RENDER_OFFLOAD", around)
        self.assertNotIn("DRI_PRIME", self.started(__NV_PRIME_RENDER_OFFLOAD="1"))

    def test_a_chip_that_is_not_ready_leaves_the_choice_to_steam(self):
        self.laptop(INTEL, NVIDIA)
        self.nvidias_libraries.unlink()
        around = self.started()
        self.assertFalse([name for name in around if "NV" in name or name == "DRI_PRIME"])
        for node in self.sysroot.glob("sys/bus/pci/devices/0000:01:00.0/drm/*"):
            node.rmdir()
        self.assertEqual(self.machine()["chips"], [])
        self.settings('[game_mode]\ngraphics_chip = "built_in"\n')
        self.assertNotIn("DRI_PRIME", self.started())

    def test_two_chips_of_one_maker_are_named_by_what_they_are(self):
        self.laptop(AMD, AMD_BUILT_IN)
        names = [chip["name"] for chip in self.machine()["chips"]]
        self.assertEqual(names, ["Graphics Card", "Built-In"])
        self.assertEqual(self.started()["DRI_PRIME"], "1002:744c!")

    def test_one_chip_or_a_desktop_has_no_choice(self):
        self.laptop(INTEL)
        self.assertEqual(self.machine()["chips"], [])
        self.settings('[game_mode]\ngraphics_chip = "built_in"\n')
        self.assertNotIn("DRI_PRIME", self.started())

    def test_a_desktop_with_two_chips_has_no_choice(self):
        self.laptop(INTEL, NVIDIA, chassis="3")
        self.assertEqual(self.machine()["chips"], [])

    def test_the_latest_dlss_needs_an_rtx_card_and_a_driver_that_can(self):
        self.settings("[game_mode]\nlatest_dlss = true\n")
        self.assertNotIn("PROTON_ENABLE_NGX_UPDATER", self.started())
        self.nvidia_card("NVIDIA GeForce RTX 4060 Laptop GPU", "620.41.03")
        self.assertTrue(self.machine()["latest_dlss"])
        around = self.started()
        self.assertEqual(around["PROTON_ENABLE_NGX_UPDATER"], "1")
        self.assertEqual(around["DXVK_NVAPI_DRS_NGX_DLSS_SR_OVERRIDE"], "on")

    def test_an_older_card_or_driver_cannot_have_the_latest_dlss(self):
        self.nvidia_card("NVIDIA GeForce GTX 1650", "620.41.03")
        self.assertFalse(self.machine()["latest_dlss"])

    def test_an_older_driver_cannot_have_the_latest_dlss(self):
        self.nvidia_card("NVIDIA GeForce RTX 4060 Laptop GPU", "580.119.02")
        self.assertFalse(self.machine()["latest_dlss"])


if __name__ == "__main__":
    unittest.main()
