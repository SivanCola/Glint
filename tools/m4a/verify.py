"""Exercise the native M4A diagnostic build. Only isolated Glint windows are captured."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "m3"))
from desktop import Desktop

os.environ["M3_PASSIVE_PREFS"] = "1"
OUT = Path("target/m4a/native")
OUT.mkdir(parents=True, exist_ok=True)
A = "3 110 166 false true false false 85 255 false 0 2 1 7 0,1,2,4,5,6,7 1 0 2 true true true 0 11 0.2 0.2 0 0 0"
B = "3 1290 145 false true false false 45 255 true 2 0 2 7 0,1,2,4,5,6,7 1 0 2 true true true 0 22 0.6 0.4 0 0 0"


def rows(width):
    return sorted((r for r in d.windows() if r[3] == width), key=lambda r: r[1])


def select(x, y):
    d.send(500, x, y, wait=0.25)


def shot(row, label):
    path = OUT / (label + ".png")
    d.shot(row, path)
    return path


def colors(label, width=260):
    # Average an interior patch of background away from any digits and labels.
    result = []
    for i, row in enumerate(rows(width)):
        path = shot(row, f"{label}-{i}")
        result.append(tuple(subprocess.check_output([
            "ffmpeg", "-v", "error", "-i", path, "-vf", "crop=6:6:14:30,scale=1:1",
            "-pix_fmt", "rgba", "-f", "rawvideo", "-"
        ])))
    print(label, result)
    assert len(result) == 2 and result[0] == result[1], result
    return result[0]


def saved():
    return d.settings.read_text().splitlines()[0]


def connect_displays():
    # An old trace can exist on restart. Wait for a native HUD before posting
    # display events to the new process and then for its shared surface.
    for _ in range(50):
        if d.windows():
            break
        time.sleep(0.1)
    d.send(-2, 2, 0)
    for _ in range(50):
        if len(d.windows()) == 2:
            return
        time.sleep(0.1)
    raise AssertionError(d.windows())


work = Path(tempfile.mkdtemp(prefix="glint-m4a.", dir="/tmp"))
print(work)
for f, contents in [("settings", A), ("settings.bak", B), ("screen-11", A), ("screen-22", B)]:
    (work / f).write_text(contents)


with Desktop(None, work=work) as d:
    connect_displays()
    d.send(-7, 0, 0)
    assert (work / "before-v4" / "screen-22").read_text() == B
    assert (work / "before-v4" / "settings").read_text() == A
    initial = saved()
    assert "palette=glint material=classic" in initial
    orig = rows(260)
    assert len(orig) == 2
    d.event(7)
    shot(rows(500)[0], "settings")
    baseline = colors("glint")
    swatches = set()
    for i, name in enumerate(["glint","graphite","ocean","sand","iris","contrast"]):
        select(55 + i * 76, 138)
        swatches.add(colors(name))
        assert rows(260) == orig
    assert len(swatches) == 6
    select(205, 139)
    dark = colors("dark")
    d.send(-7, 1, 0)
    light = colors("light")
    assert light[0] > dark[0]+100
    d.send(-7, 0, 0)
    assert colors("dark-again") == dark
    select(410, 365)
    assert colors("minimal")[3] < 5
    select(460, 409)  # Inactive opacity while minimal
    select(410, 240)
    shot(rows(500)[0], "ocean-minimal")
    assert len(rows(190)) == 2
    select(337, 78)
    select(290, 161)  # Switch display with an unsaved draft
    assert len(rows(190)) == 2 and rows(190)[1][1] > 1050, d.windows()
    d.event(17)  # Esc
    assert not rows(500) and saved() == initial
    assert colors("cancelled") == baseline
    print("PASS all palettes, live shared surfaces, automatic light/dark, cross-screen draft cancellation")
    d.event(7)
    select(205, 139)
    select(410, 365)
    select(460, 409)
    select(410, 240)
    select(337, 78)
    select(290, 161)
    (work / ".next").mkdir()
    select(431, 537)
    assert rows(500) and saved() == initial
    shot(rows(500)[0], "retry")
    (work / ".next").rmdir()
    select(431, 537)
    assert not rows(500)
    assert "palette=ocean material=minimal" in saved()
    assert saved().split()[7:12] == ["85","255","true","0","2"]
    assert saved().split()[22] == "22"
    shot(rows(190)[1], "minimal-saved")
    d.send(-5, 155, 126)
    assert saved().split()[22] == "11" and len(rows(190)) == 2
    d.send(-5, 1100, 155)
    assert saved().split()[22] == "22" and len(rows(190)) == 2
    d.send(-2, 1, 0)
    assert len(rows(190)) == 1
    d.event(7)
    select(354, 140)
    select(213, 365)
    select(431, 537)
    d.send(-2, 2, 0)
    assert "palette=iris material=classic" in saved()
    assert rows(190)[1][1:3] == (1100, 155), rows(190)
    print("PASS save error and retry, inactive opacity, drag, unplug, reconnect")
with Desktop(None, work=work) as d:
    connect_displays()
    assert rows(190)[1][1:3] == (1100, 155)
    d.event(7)
    select(337, 78)
    select(290, 161)
    select(431, 537)
    assert rows(190)[0][1:3] == (155, 126) and "palette=iris" in saved()
    d.event(7)
    select(315, 282)
    shot(rows(500)[0], "light-iris")
    select(343, 538)
    d.event(7)
    select(410, 365)
    select(431, 537)
    d.send(190, 24, 20)
    assert rows(370)
    shot(rows(370)[0], "detail")
    d.event(3)
    d.event(5)
    d.send(-6, 0, 0)
    assert "pass=1" in d.log.read_text()
    d.reopen()
    d.send(-6, 0, 0)
    assert rows(500) and "pass=0" in d.log.read_text().split("POLICY")[-1]
    select(70, 538)
    select(431, 537)
    assert "palette=glint material=classic" in saved()
    assert rows(260)
    print("PASS restart, independent placement, detail, click-through recovery, reset")
