#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Takes the captures of docs/images/app/ with ADB Scan's capture mode, from an Android emulator.

The app runs with a throwaway profile and talks to its own ADB server, so no real device and none
of your settings can show up. Start an emulator for that server first:

    ANDROID_ADB_SERVER_PORT=5038 emulator -avd <name> -port 5600 -no-window

Needs a release build and Pillow. The window must keep the focus while it is captured: a capture
with a dimmed header bar is taken again.
Usage: python3 scripts/showcase/capture.py [--serial emulator-5600] [--port 5038] [name ...]"""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs" / "images" / "app"
APP = ROOT / "target" / "release" / "adb-scan"
# name -> (steps of ADB_SCAN_PAGES, the last one is kept, milliseconds per step). Each one is taken
# in light and in dark, as <name>-<theme>.png.
SHOTS = {
    "overview": ("dashboard", 16000),
    "performance": ("performance", 30000),
    "apps": ("apps,app:com.android.settings", 9000),
    "control": ("control", 9000),
    "screen": ("mirror", 9000),
    "security": ("security,click:Analyse now", 25000),
}


def focused(file):
    """The title of the header bar keeps its full contrast only in the focused window."""
    low, high = Image.open(file).convert("L").crop((660, 30, 900, 160)).getextrema()
    return high - low > 170


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--serial", default="emulator-5600")
    options.add_argument("--port", default="5038")
    options.add_argument("names", nargs="*")
    options = options.parse_args()
    if unknown := set(options.names) - set(SHOTS):
        raise SystemExit(f"Unknown: {', '.join(unknown)}. Captures: {', '.join(SHOTS)}")
    env = {**os.environ, "ANDROID_ADB_SERVER_PORT": options.port, "ADB_MDNS_AUTO_CONNECT": "0",
           "ADB_LOCAL_TRANSPORT_MAX_PORT": "5555"}

    def adb(*args):
        return subprocess.run(["adb", "-s", options.serial, *args], env=env, capture_output=True, text=True,
                              check=True).stdout.strip()

    if not options.serial.startswith("emulator-") or adb("shell", "getprop", "ro.kernel.qemu") != "1":
        raise SystemExit("Captures are only taken from an emulator")
    # A sample battery state.
    adb("shell", "dumpsys", "battery", "unplug")
    adb("shell", "dumpsys", "battery", "set", "level", "73")
    adb("shell", "dumpsys", "battery", "set", "status", "3")

    OUT.mkdir(parents=True, exist_ok=True)
    failed = []
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temporary:
        for name, theme in [(n, t) for n in options.names or SHOTS for t in ("light", "dark")]:
            pages, delay = SHOTS[name]
            run = Path(temporary, f"{name}-{theme}")
            for folder in ("config/adb-scan", "data", "cache", "state", "shots"):
                (run / folder).mkdir(parents=True)
            (run / "config/adb-scan/config.json").write_text(
                f'{{"theme":"{theme}","tools_wizard_seen":true,"first_run":false}}\n')
            (run / "config/user-dirs.dirs").write_text(
                'XDG_PICTURES_DIR="$HOME/Pictures"\nXDG_VIDEOS_DIR="$HOME/Videos"\n')
            app_env = {**env, "XDG_CONFIG_HOME": str(run / "config"), "XDG_DATA_HOME": str(run / "data"),
                       "XDG_CACHE_HOME": str(run / "cache"), "XDG_STATE_HOME": str(run / "state"),
                       "ADB_SCAN_LANG": "en", "ADB_SCAN_SHOT_SCALE": "2", "ADB_SCAN_PAGES": pages,
                       "ADB_SCAN_SCREENSHOT": str(run / "shots"), "ADB_SCAN_SHOT_DELAY": str(delay)}
            last = pages.split(",")[-1].replace(":", "_").replace(".", "_")
            file = run / "shots" / f"{last}.png"
            for _ in range(5):
                file.unlink(missing_ok=True)
                subprocess.run([str(APP)], env=app_env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                               timeout=180)
                if file.exists() and focused(file):
                    shutil.copy(file, OUT / f"{name}-{theme}.png")
                    print(f"{name}-{theme}", flush=True)
                    break
                time.sleep(3)
            else:
                failed.append(f"{name}-{theme}")
    if failed:
        sys.exit(f"Not captured: {', '.join(failed)}")


if __name__ == "__main__":
    main()
