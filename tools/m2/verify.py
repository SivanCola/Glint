"""Local macOS integration tests. Requires an idle GUI session, no global input."""

import argparse
import csv
import os
import subprocess as sp
import tempfile
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--seconds", default=10, type=int)
args = parser.parse_args()
work = Path(tempfile.mkdtemp(prefix="rune-check.", dir="/tmp"))
print("Isolated results", work, flush=True)
settings = work / "settings"
settings.write_text("1 120 110 false true false false 94")
log = work / "events.log"
trace = work / "trace.csv"
app = sp.Popen(
    ["target/m2/diagnostic"],
    stdin=sp.PIPE,
    stderr=log.open("w"),
    env=dict(
        os.environ, RUNE_MONITOR_TEST_HOME=str(work), RUNE_MONITOR_TRACE=str(trace)
    ),
    text=True,
)


def click(w, x, y):
    print(w, x, y, file=app.stdin, flush=True)
    time.sleep(0.52 if w < 0 else 0.28)


def window(width, shot=None):
    for _ in range(10):
        rows = sp.check_output(["target/m2/list", str(app.pid)], text=True)
        for row in rows.splitlines():
            wid, x, y, w, h, _level = map(int, row.split())
            if w == width:
                if shot:
                    sp.run(
                        [
                            "screencapture",
                            "-xo",
                            "-l",
                            str(wid),
                            str(work / (shot + ".png")),
                        ],
                        check=True,
                    )
                return x, y, h
        time.sleep(0.1)
    raise RuntimeError(
        f"Expected {width} pt surface, found {rows}: {log.read_text()[-360:]}"
    )


def panel():
    click(370, 294, 443)
    window(464)


try:
    assert window(260) == (120, 110, 58)
    click(-260, 20, 20)
    assert window(190) == (120, 110, 40)
    click(-190, 30, 20)
    assert window(260) == (120, 110, 58)
    print("PASS native menu resize both directions")
    click(260, 21, 32)
    panel()
    click(464, 373, 118)
    click(464, 316, 421)
    assert window(260) == (120, 110, 58)
    click(260, 21, 32)
    panel()
    click(464, 373, 118)
    click(464, 316, 69)
    for x, y in [
        (100, 147),
        (282, 147),
        (100, 189),
        (282, 189),
        (100, 260),
        (282, 260),
        (100, 302),
        (282, 302),
    ]:
        click(464, x, y)
    click(464, 394, 421)
    assert window(190) == (120, 110, 40)
    assert settings.read_text().split()[-2:] == ["0", "true"]
    assert "sources mask=00 cf/io/smc/pressure=[0, 0, 0, 0]" in log.read_text()
    click(190, 138, 20)
    window(370, "disabled")
    off = log.read_text().split("sources mask=00")[-1]
    assert "Measured(" not in off
    panel()
    click(464, 316, 69)
    # Activate all except GPU and memory pressure.
    for x, y in [
        (100, 147),
        (282, 147),
        (100, 189),
        (282, 260),
        (100, 302),
        (282, 302),
    ]:
        click(464, x, y)
    click(464, 397, 421)
    click(190, 26, 18)
    window(370)
    assert settings.read_text().split()[-2:] == ["231", "true"]
    partial = log.read_text().split("sources mask=e7")[-1]
    assert "Measured(Fan" in partial and "Measured(Gpu" not in partial
    print(
        "PASS version 1 migration, cancel, eight switches, pressure unsubscribe, partial collection"
    )
    panel()
    click(464, 316, 69)
    click(464, 100, 260)
    click(464, 282, 189)
    click(464, 397, 421)
    assert settings.read_text().split()[-2:] == ["255", "true"]
    click(190, 21, 19)
    window(370)
    click(190, 21, 19)
    click(190, 73, 19)
    window(370)
    click(190, 73, 19)
    click(190, 142, 19)
    window(370)
    click(370, 221, 69)
    time.sleep(1)
    start = len(trace.read_text().splitlines())
    sp.run(
        ["python3", "tools/m1/profile.py", str(app.pid), str(args.seconds)],
        stdout=(work / "detail.json").open("w"),
        check=True,
    )
    rows = list(csv.reader(trace.open()))[start:]
    assert len(rows) >= args.seconds - 1 and all(
        float(r[1]) >= 0 and float(r[3]) >= 0 for r in rows
    )
    print(
        "PASS valid core intervals",
        len(rows),
        "draws",
        int(rows[-1][-1]) - int(rows[0][-1]),
    )
    window(190, "mini")
    for name, x, y in [
        ("gpu", 222, 72),
        ("memory", 141, 70),
        ("temperature", 160, 322),
        ("disk", 100, 400),
        ("fan", 100, 363),
        ("pressure", 100, 286),
        ("network", 310, 73),
        ("cpu", 54, 73),
    ]:
        click(370, x, y)
        window(370, name)
    panel()
    window(464, "settings")
    click(464, 312, 68)
    window(464, "metrics")
    click(464, 136, 418)
    assert app.wait(timeout=3) == 0
    assert "No matching surface" not in log.read_text()
    assert (
        log.read_text()
        .rstrip()
        .endswith("sources mask=00 cf/io/smc/pressure=[0, 0, 0, 0]")
    )
    print("PASS eight detail views, release, exit")
finally:
    if app.poll() is None:
        app.terminate()
        app.wait(timeout=5)
