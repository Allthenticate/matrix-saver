"""Make MatrixRain the screen saver for every display and space of the logged-in user (macOS 14+)."""

import datetime
import os
import plistlib
import shutil
import subprocess
import urllib.parse

STORE = os.path.expanduser("~/Library/Application Support/com.apple.wallpaper/Store/Index.plist")
SAVER = os.path.expanduser("~/Library/Screen Savers/MatrixRain.saver")
CHOICE = {
    "Provider": "com.apple.wallpaper.choice.screen-saver",
    "Files": [],
    "Configuration": plistlib.dumps(
        {"module": {"relative": "file://" + urllib.parse.quote(SAVER)}}, fmt=plistlib.FMT_BINARY
    ),
}


def select(node):
    """Point every `Idle` entry under node at MatrixRain; returns how many were changed."""
    changed = 0
    if isinstance(node, dict):
        idle = node.get("Idle")
        if isinstance(idle, dict) and "Content" in idle:
            idle["Content"]["Choices"] = [dict(CHOICE)]
            idle["Content"]["EncodedOptionValues"] = "$null"
            idle["LastSet"] = datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None)
            changed += 1
        changed += sum(select(value) for value in node.values())
    return changed


if not os.path.exists(STORE + ".before-matrixrain"):
    shutil.copy2(STORE, STORE + ".before-matrixrain")
with open(STORE, "rb") as handle:
    index = plistlib.load(handle)
count = select(index)
with open(STORE, "wb") as handle:
    plistlib.dump(index, handle, fmt=plistlib.FMT_BINARY)
subprocess.run(["killall", "WallpaperAgent"], check=False)
print(f"selected MatrixRain in {count} entries")
