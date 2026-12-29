"""Exercise the archived production binary with an isolated current and previous profiles."""

import os
import plistlib
import subprocess as sp
import sys
import tempfile
import time
from pathlib import Path

stage = "M4C" if sys.argv[1:] == ["--m4c"] else "M4B"
build, old, baseline = ("9", "8", "M4B") if stage == "M4C" else ("8", "7", "M4A")
archive = Path(f"dist/{stage}/Glint-{stage}-arm64.zip").resolve()
out = Path(f"target/{stage.lower()}/package")
out.mkdir(parents=True, exist_ok=True)
sp.run(
    ["shasum", "-a", "256", "-c", archive.name + ".sha256"],
    cwd=archive.parent,
    check=True,
)
sp.run(["swiftc", "tools/m2/list.swift", "-o", out / "list"], check=True)


def check(mode, selection, *, version=build):
    env = dict(os.environ, GLINT_TEST_HOME=str(profile))
    env.pop("RUNE_SYSTEM_MATERIAL", None)
    if mode:
        env["RUNE_SYSTEM_MATERIAL"] = mode
    app = bundle if version == build else previous
    process = sp.Popen([app / "Contents/MacOS/Glint"], env=env)
    try:
        for _ in range(40):
            assert process.poll() is None
            rows = sp.check_output(
                [out / "list", str(process.pid)], text=True
            ).splitlines()
            if rows:
                break
            time.sleep(0.1)
        assert len(rows) == 1, rows
        number, x, y, width, height, _level = map(int, rows[0].split())
        assert (x, y, width, height) == (124, 97, 190, 40), rows
        time.sleep(1)
        label = (
            "rollback" if version == old else mode or selection.split()[0].split("=")[1]
        )
        sp.run(
            ["screencapture", "-xo", "-l", str(number), out / (label + ".png")],
            check=True,
        )
        assert selection in prefs.read_text(), prefs.read_text()
        print("PASS", label, width, height, selection)
    finally:
        process.terminate()
        process.wait(timeout=5)


with tempfile.TemporaryDirectory(prefix="glint-archive.", dir="/private/tmp") as temp:
    profile = Path(temp) / "profile"
    profile.mkdir()
    prefs = profile / "settings"
    sp.run(["ditto", "-x", "-k", archive, temp], check=True)
    bundle = Path(temp) / "Glint.app"
    sp.run(["codesign", "--verify", "--deep", "--strict", bundle], check=True)
    info = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
    assert info["CFBundleVersion"] == build and info["LSMinimumSystemVersion"] == "14.0"
    base = (
        "4 124 97 false true false false 90 255 true 0 1 1 7 0,1,2,4,5,6,7 "
        "1 0 2 true true false 0 0 - - 0 0 0 palette=ocean "
    )
    prefs.write_text(base + "material=classic")
    check(None, "material=classic")
    selection = "material=glass glass=clear"
    prefs.write_text(base + selection)
    for mode in ("legacy", "off", None):
        check(mode, selection)

    previous = Path(f"dist/{baseline}/Glint.app").resolve()
    if previous.exists():
        sp.run(["codesign", "--verify", "--strict", previous], check=True)
        assert (
            plistlib.loads((previous / "Contents/Info.plist").read_bytes())[
                "CFBundleVersion"
            ]
            == old
        )
        backup = prefs.read_bytes()
        check(None, "palette=ocean", version=old)
        prefs.write_bytes(backup)
        check(None, selection)
