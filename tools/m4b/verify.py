"""Inspect mounted AppKit views in the desktop-test build using isolated profiles."""

import os
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "m3"))
from desktop import Desktop

os.environ["M3_PASSIVE_PREFS"] = "1"
OUT = Path("target/m4b/shots")
OUT.mkdir(parents=True, exist_ok=True)
G = "NSGlassEffectView"
F = "NSVisualEffectView"
REGULAR = (G, 0)
CLEAR = (G, 1)
FROST = (F, -1)


def one(width):
    rows = [w for w in d.windows() if w[3] == width]
    assert len(rows) == 1, (width, d.windows())
    return rows[0]


def click(x, y):
    d.send(500, x, y)


def inspect(label, wanted, wait=0.25, capture=False):
    time.sleep(wait)
    d.send(-11, 0, 0, wait=0.18)
    found, roots = {}, {}
    for line in d.log.read_text().split("END-EFFECTS")[-2].splitlines():
        if not line.startswith(("ROOT ", "EFFECT ")):
            continue
        entry = dict(pair.split("=", 1) for pair in line.split()[1:])
        key = int(entry["win"])
        if line.startswith("ROOT "):
            roots[key] = entry
        elif float(entry["alpha"]) > 0:
            assert entry["host"] == "RuneMaterialHost"
            assert key not in found, ("duplicate effect", label, entry)
            found[key] = entry
    windows = d.windows()
    assert len(windows) == len(wanted), (label, windows)
    summary = {}
    for number, x, y, width, height, layer in windows:
        if width == 500:
            name, box = "settings", (0, 468, 500, 51)
        elif width == 370:
            name, box = "detail", (0, 358, 370, 110)
        else:
            name = (
                "copy" if roots[number]["pass"] == "1" and "copy" in wanted else "hud"
            )
            box = (0, 0, width, height)
        assert name not in summary and name in wanted, (label, name, roots, windows)
        effect = found.get(number)
        actual = None
        if effect:
            assert effect["root"] == roots[number]["root"]
            actual = (effect["class"], int(effect["style"]))
            assert tuple(map(int, effect["frame"].split(","))) == box, (
                label,
                name,
                effect,
                box,
            )
        assert actual == wanted[name], (
            label,
            name,
            actual,
            wanted[name],
            d.log.read_text()[-1100:],
        )
        if capture:
            d.shot((number,), OUT / f"{label}-{name}.png")
        summary[name] = (roots[number]["root"], effect and effect["ptr"])
    print("PASS", label, summary, flush=True)
    return summary


with Desktop("2 950 95 false true false false 94 255 false") as d:
    print(d.work, flush=True)
    time.sleep(0.7)
    d.event(7)
    click(356, 367)
    click(434, 538)
    original = inspect("regular", {"hud": REGULAR}, capture=True)["hud"]
    for i in range(10):
        d.send(-5, 950 + 6 * i, 95 + 4 * i, wait=0.14)
        d.event(20, wait=0.19)
        d.send(190 if i % 2 == 0 else 260, 26, 19, wait=0.17)
        one(370)
        d.event(3, wait=0.14)
        d.event(23, wait=0.15)
        d.event(23, wait=0.15)
        d.event(6, wait=0.16)
        assert not d.windows()
        d.event(22, wait=0.2)
        assert inspect("cycle" + str(i), {"hud": REGULAR}, wait=0.12)["hud"] == original
    d.event(7)
    click(354, 140)  # Iris
    click(398, 411)
    inspect("clear", {"hud": CLEAR, "settings": CLEAR}, capture=True)
    click(436, 534)
    assert "material=glass glass=clear" in d.settings.read_text()
    d.send(260, 36, 28)
    inspect("cpu", {"hud": CLEAR, "detail": CLEAR}, capture=True)
    d.send(370, 307, 70)
    inspect("network", {"hud": CLEAR, "detail": CLEAR}, capture=True)
    d.send(-13, 1, 0)
    inspect("detail-failure", {"hud": CLEAR, "detail": None}, wait=1.4)
    d.send(-13, -1, -1)
    inspect("detail-restored", {"hud": CLEAR, "detail": CLEAR})
    d.send(370, 334, 24)
    assert len(d.windows()) == 1
    d.event(7)
    for tab in [1, 2, 3, 4, 0]:
        click(65 + 91 * tab, 77)
        inspect("tab" + str(tab), {"hud": CLEAR, "settings": CLEAR}, wait=0.08)
    click(307, 283)
    click(396, 241)
    inspect("light-mini", {"hud": CLEAR, "settings": CLEAR}, capture=True)
    click(270, 368)
    inspect("frost", {"hud": FROST, "settings": FROST}, capture=True)
    click(348, 536)
    inspect("cancel", {"hud": CLEAR})
    saved = d.settings.read_text()
    d.event(7)
    for caps, expected, label in [
        (1, FROST, "legacy"),
        (0, None, "disabled"),
        (7, None, "reduce"),
        (11, REGULAR, "contrast"),
        (3, CLEAR, "recovered"),
    ]:
        d.send(-12, caps, 0)
        inspect(label, {"hud": expected, "settings": expected}, capture=True)
        assert d.settings.read_text() == saved
    d.send(-13, 0, 4)
    inspect("clear-failure", {"hud": REGULAR, "settings": CLEAR}, wait=0.65)
    d.send(-13, 0, 0)
    inspect("hud-failure", {"hud": None, "settings": CLEAR}, wait=1.4)
    assert d.settings.read_text() == saved
    d.send(-13, 2, 0)
    inspect("nav-failure", {"hud": CLEAR, "settings": None}, wait=1.4, capture=True)
    d.send(-13, -1, -1)
    inspect("nav-restored", {"hud": CLEAR, "settings": CLEAR})
    d.send(-2, 2, 0)
    click(337, 78)
    click(450, 264)
    click(58, 78)
    inspect("mirror", {"hud": CLEAR, "settings": CLEAR, "copy": CLEAR}, capture=True)
    d.send(-13, 3, 0)
    inspect(
        "copy-failure",
        {"hud": CLEAR, "settings": CLEAR, "copy": None},
        wait=1.4,
        capture=True,
    )
    d.send(-13, -1, -1)
    inspect("copy-restored", {"hud": CLEAR, "settings": CLEAR, "copy": CLEAR})
    d.send(-12, 1, 0)
    click(208, 142)
    click(436, 537)
    assert "palette=ocean material=glass glass=clear" in d.settings.read_text()
    inspect("saved-fallback", {"hud": FROST, "copy": FROST})
    d.send(-12, 3, 0)
    inspect("saved-restored", {"hud": CLEAR, "copy": CLEAR})
    d.event(7)
    d.send(-12, 7, 0)
    click(210, 367)
    click(438, 537)
    d.send(-12, 3, 0)
    inspect("explicit-classic", {"hud": None, "copy": None})
    assert "material=classic glass=clear" in d.settings.read_text()
    assert "MaterialFailure(0, 5)" not in d.log.read_text()
