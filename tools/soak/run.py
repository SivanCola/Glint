"""Long-running isolated HUD. Synthetic events are confined to this instance."""

import argparse
import csv
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "m4c"))
from session import BIN, Session, usage


def check(test, reason):
    if not test:
        raise RuntimeError(reason)


def snapshot(app, stage):
    for _ in range(4):
        state = app.state()
        windows = app.windows()
        if state["suspended"] or bool(windows) == bool(state["visible"]):
            break
        time.sleep(0.4)
    if not state["suspended"]:
        check(
            len(windows) == int(state["visible"]),
            f"missing or extra window at {stage}: {windows}",
        )
    return dict(
        epoch=time.time(),
        stage=stage,
        windows=len(windows),
        **state,
        **usage(app.proc.pid),
    )


class SessionSuspended(Exception):
    """A real macOS sleep or lock has interrupted a synthetic event sequence."""


def cycle(app, record):
    base = record("before")
    if base["suspended"]:
        return False
    for width in (190, 260):
        app.event(20)
        time.sleep(0.7)
        record("resize")
        windows = app.windows()
        check(len(windows) == 1 and windows[0][3] == width, "resize did not settle")
    app.fixture(3)
    app.fixture(5)
    time.sleep(3.4)
    fault = record("fault")
    check(
        fault["failures"] > base["failures"] and not fault["net"] and fault["cpu"],
        "fault isolation",
    )
    app.fixture(4)
    app.fixture(6)
    time.sleep(3.5)
    restored = record("recovered")
    check(
        restored["recovered"] > fault["recovered"] and restored["cpu"],
        "sensor recovery",
    )
    if base["net"]:
        check(restored["net"], "network recovery")
    app.event(6)
    time.sleep(0.75)
    hidden = record("hidden")
    check(
        not any(hidden[k] for k in ("windows", "visible", "mask", "watch", "history")),
        "hidden subscriptions",
    )
    time.sleep(1.5)
    paused = record("paused")
    check(
        all(paused[k] == hidden[k] for k in ("draws", "samples", "reads")),
        "activity while hidden",
    )
    app.event(22)
    time.sleep(0.75)
    app.event(10, 6)
    time.sleep(0.65)
    sleep = record("sleep")
    check(
        sleep["suspended"] & 64
        and not any(sleep[k] for k in ("windows", "watch", "mask")),
        "synthetic sleep",
    )
    app.event(11, 6)
    time.sleep(2.4)
    wake = record("wake")
    check(
        wake["mask"] == 255
        and wake["watch"] == 1
        and wake["cpu"]
        and wake["windows"] == 1,
        "wake and reset",
    )
    return True


def run(folder, seconds, period):
    folder.mkdir(parents=True)
    with (
        Session(folder / "app", material="glass") as app,
        (folder / "resources.csv").open("x") as f,
    ):
        app.fixture(2)
        time.sleep(2.4)
        start = time.monotonic()
        writer = None
        baseline = []

        def record(stage):
            nonlocal writer
            row = snapshot(app, stage)
            if not writer:
                writer = csv.DictWriter(f, fieldnames=row)
                writer.writeheader()
            writer.writerow(row)
            f.flush()
            if stage not in ("steady", "before") and row["suspended"] & ~64:
                raise SessionSuspended
            return row

        cycles = 0
        next_fault = start
        last = None
        while True:
            if time.monotonic() >= next_fault:
                try:
                    completed = cycle(app, record)
                except SessionSuspended:
                    # Undo only test-owned switches. Do not wake a real locked session.
                    app.fixture(4)
                    app.fixture(6)
                    app.event(11, 6)
                    if not app.state()["visible"]:
                        app.event(22)
                    time.sleep(0.5)
                    if (folder / "app/settings").read_text().split()[9] == "true":
                        app.event(20)
                    completed = False
                if completed:
                    cycles += 1
                next_fault = time.monotonic() + (period if completed else 60)
                last = None
            row = record("steady")
            if not row["suspended"]:
                check(
                    row["watch"] == 1 and row["mask"] == 255 and row["visible"],
                    "lost subscription",
                )
                if (
                    last
                    and not last["suspended"]
                    and row["epoch"] - last["epoch"] < 75
                    and row["history"] >= 2
                ):
                    check(row["samples"] > last["samples"], "stalled sampling")
                baseline.append(row)
            last = row
            elapsed = time.monotonic() - start
            status = {
                "seconds": round(elapsed, 2),
                "target": seconds,
                "pid": app.proc.pid,
                "cycles": cycles,
                "latest": row,
            }
            temp = folder / "progress.tmp"
            temp.write_text(json.dumps(status, indent=2))
            temp.replace(folder / "progress.json")
            if elapsed >= seconds:
                break
            time.sleep(
                min(
                    60, max(2, seconds - elapsed), max(2, next_fault - time.monotonic())
                )
            )
        check(bool(cycles), "no fault cycle")
        print(json.dumps(status), flush=True)
    # Require a clean exit before reporting completion.
    tail = baseline[5:]
    growing = []
    for key in ["footprint", "ports", "threads", "fds"]:
        seq = [r[key] for r in tail]
        if (
            len(seq) >= 60
            and seq[-1] > seq[0]
            and all(a <= b for a, b in zip(seq, seq[1:]))
        ):
            growing.append(key)
    summary = {
        "seconds": elapsed,
        "cycles": cycles,
        "full": seconds >= 86400 and elapsed >= 86400,
        "monotone": growing,
        "ranges": {
            key: [
                min(r[key] for r in baseline),
                max(r[key] for r in baseline),
                baseline[-1][key],
            ]
            for key in [
                "threads",
                "ports",
                "fds",
                "history",
                "longest",
                "footprint",
                "samples",
            ]
        },
    }
    (folder / "summary.json").write_text(json.dumps(summary, indent=2))
    check(not growing, f"sustained growth: {growing}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--seconds", type=int, default=86400)
    parser.add_argument("--out", type=Path, default=BIN / "soak")
    args = parser.parse_args()
    run(args.out, args.seconds, 1785)
