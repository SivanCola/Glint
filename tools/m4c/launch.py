"""Check the actual Launch Services rendering policy with two native windows."""

import os
import plistlib
import shutil
import subprocess as sp
import tempfile
import time
from pathlib import Path

from session import BIN, usage

with tempfile.TemporaryDirectory(prefix="glint-launch.", dir="/private/tmp") as temp:
    root = Path(temp)
    bundle = root / "GlintProbe.app"
    contents = bundle / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    info = plistlib.loads(Path("dist/M4C/Glint.app/Contents/Info.plist").read_bytes())
    info["CFBundleIdentifier"] = "local.glint.validation"
    info["CFBundleExecutable"] = "GlintProbe"
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    shutil.copy2(BIN / "probe", contents / "MacOS/GlintProbe")
    sp.run(["codesign", "--force", "--sign", "-", bundle], check=True)
    (root / "settings").write_text(
        "4 62 77 true true true false 94 255 false 0 0 1 7 0,1,2,4,5,6,7 1 0 0 true false true 0 0 - - 0 0 0 palette=glint material=glass glass=regular"
    )
    fifo = root / "commands"
    os.mkfifo(fifo)
    with os.fdopen(os.open(fifo, os.O_RDWR), "w") as pipe:
        sp.run(
            [
                "open",
                "-ng",
                "--env",
                f"GLINT_TEST_HOME={temp}",
                "--stdin",
                fifo,
                "--stdout",
                root / "out",
                "--stderr",
                root / "err",
                bundle,
            ],
            check=True,
            timeout=6,
        )
        try:
            for _ in range(70):
                if (root / "out").exists() and "READY " in (root / "out").read_text():
                    break
                time.sleep(0.1)
            assert "READY " in (root / "out").read_text(), (root / "err").read_text()
            print("-2 2 0\n-1 26 2", file=pipe, flush=True)
            time.sleep(3)
            pid = int(
                sp.check_output(
                    ["pgrep", "-f", str(contents / "MacOS/GlintProbe")], text=True
                )
            )
            rows = sp.check_output([BIN / "list", str(pid)], text=True)
            assert len(rows.splitlines()) == 2, rows
            print("-11 0 0", file=pipe, flush=True)
            time.sleep(0.4)
            report = (root / "err").read_text()
            assert (
                report.count("pass=1") == 2
                and report.count("class=NSGlassEffectView") == 2
            ), report
            footprint = usage(pid)["footprint"]
            print("Launch Services mirror footprint", footprint)
            assert footprint < 50_000_000
        finally:
            print("-1 8 0", file=pipe, flush=True)
            time.sleep(0.8)
