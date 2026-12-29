"""Verify a candidate and roll back using only disposable profiles and local ZIPs."""
import os
from pathlib import Path
import plistlib
import shutil
import subprocess as sp
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/m4a"
OUT.mkdir(parents=True, exist_ok=True)
V3 = "3 124 97 false true false false 90 255 true 0 1 1 7 0,1,2,4,5,6,7 1 0 2 true true false 0 0 - - 0 0 0"
LIST = OUT / "list"
sp.run(["swiftc", ROOT / "tools/m2/list.swift", "-o", LIST], check=True)


def extract(stage, number):
    dest = OUT / f"build-{number}"
    archive = ROOT / f"dist/Glint-{stage}-arm64.zip"
    sp.run(["shasum", "-a", "256", "-c", archive.name + ".sha256"], cwd=archive.parent, check=True)
    sp.run(["ditto", "-x", "-k", archive, dest], check=True)
    app = dest / "Glint.app"
    sp.run(["codesign", "--verify", "--strict", app], check=True)
    version = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    assert version["CFBundleVersion"] == str(number)
    return app / "Contents/MacOS/Glint"


def run(executable, profile, label):
    env = dict(os.environ, GLINT_TEST_HOME=str(profile))
    app = sp.Popen([executable], env=env)
    try:
        for _ in range(40):
            time.sleep(0.15)
            assert app.poll() is None
            rows = sp.check_output([LIST, str(app.pid)], text=True).splitlines()
            if rows:
                break
        assert len(rows) == 1, rows
        win, x, y, width, height, _ = map(int, rows[0].split())
        assert (x, y, width, height) == (124, 97, 190, 40), rows
        time.sleep(1.5)
        sp.run(["screencapture", "-xo", "-l", str(win), OUT/f"{label}.png"], check=True)
        print(label, rows[0])
    finally:
        if app.poll() is None:
            app.terminate()
        app.wait(timeout=5)


with tempfile.TemporaryDirectory(prefix="glint-restore.", dir="/tmp") as temp:
    base = Path(temp)
    new = extract("M4A", 7)
    old = extract("M3", 6)
    profile = base / "upgrade"
    profile.mkdir()
    originals = {"settings": V3, "settings.bak": V3.replace("90 255","80 255"),
                 "screen-11": V3.replace("0 0 - -","0 11 - -")}
    for name, data in originals.items():
        (profile / name).write_text(data)
    run(new, profile, "v4-upgrade")
    migrated = (profile / "settings").read_text()
    assert migrated.startswith("4 ") and "palette=glint material=classic" in migrated
    assert "screen 11 " in migrated
    restore = base / "restore"
    shutil.copytree(profile / "before-v4", restore)
    assert {f.name:f.read_text() for f in restore.iterdir()} == originals
    run(old, restore, "v3-restore")
    run(new, profile, "v4-restart")
    assert (profile / "settings").read_text() == migrated
    print("PASS migrated, restored M3, and reopened M4A with unchanged placement")
