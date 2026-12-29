"""Record only live Glint and a synthetic AppKit background, at four frames/s."""

import os
import subprocess as sp
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "m3"))
from desktop import Desktop

out = Path("target/m4b")
frames = out / "frames"
frames.mkdir(parents=True, exist_ok=True)
os.environ["M3_PASSIVE_PREFS"] = "1"
sp.run(
    [
        "clang",
        "-mmacosx-version-min=14.0",
        "-Wno-deprecated-declarations",
        "-fobjc-arc",
        "tools/m4b/backdrop.m",
        "-framework",
        "AppKit",
        "-framework",
        "CoreGraphics",
        "-o",
        out / "backdrop",
    ],
    check=True,
)
with Desktop("2 1120 116 false true false false 94 255 false") as d:
    d.event(7)
    d.send(500, 205, 140)
    time.sleep(1.6)
    win = next(w for w in d.windows() if w[3] == 260)
    bg = sp.Popen(
        [out / "backdrop", str(win[1] - 80), str(win[2] - 51), frames],
        stdin=sp.PIPE,
        stdout=sp.PIPE,
        text=True,
    )
    try:
        assert bg.stdout.readline().strip() == "ready"
        start = time.monotonic()
        for i in range(56):
            if i in (8, 16, 24, 32, 40, 48):
                x, y = {
                    8: (275, 370),
                    16: (355, 370),
                    24: (395, 410),
                    32: (310, 284),
                    40: (226, 410),
                    48: (275, 370),
                }[i]
                d.send(500, x, y, wait=0.05)
            print(i, win[0], int(i >= 32), file=bg.stdin, flush=True)
            assert bg.stdout.readline().strip() == "ok"
            time.sleep(max(0, start + (i + 1) / 4 - time.monotonic()))
    finally:
        bg.stdin.close()
        bg.wait(timeout=5)
sp.run(
    [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-framerate",
        "4",
        "-i",
        frames / "%04d.png",
        "-frames:v",
        "336",
        "-vf",
        "fps=24",
        "-vcodec",
        "libx264",
        "-crf",
        "14",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        out / "materials.mp4",
    ],
    check=True,
)
