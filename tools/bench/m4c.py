"""Measure Glint CPU as percent of one core. Never combine warm-up samples."""

import argparse
import csv
import hashlib
import json
import math
import os
import re
import statistics
import subprocess as sp
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "m4c"))
from session import BIN, Session, usage

MODES = [
    "static",
    "static-pass",
    "daily",
    "daily-pass",
    "hidden",
    "sleep",
    "mirror",
    "glass",
    "detail",
]


def output(*args):
    return sp.check_output(args, text=True, timeout=10).strip()


def env():
    return {
        "start": time.ctime(),
        "mac": output("sw_vers", "-productVersion"),
        "chip": output("sysctl", "-n", "machdep.cpu.brand_string"),
        "git": output("git", "rev-parse", "HEAD"),
        "dirty": bool(output("git", "status", "--porcelain")),
        "probe_sha256": hashlib.sha256((BIN / "probe").read_bytes()).hexdigest(),
        "rune": re.search("rune[^#]+#([0-9a-f]{40})", Path("Cargo.lock").read_text())[
            1
        ],
        "screens_maxHz": output("swift", "tools/bench/display.swift"),
        "power": output("pmset", "-g", "batt").splitlines()[0],
    }


def gpu():
    found = re.search(
        r'"Device Utilization %"=(\d+)',
        output("ioreg", "-r", "-c", "IOAccelerator", "-d", "1"),
    )
    return int(found[1]) if found else None


def p95(values):
    return sorted(values)[math.ceil(0.95 * len(values)) - 1]


def check(app, mode):
    s = app.state()
    count = (
        0 if mode in ("hidden", "sleep") else 2 if mode in ("mirror", "detail") else 1
    )
    win = app.windows()
    frozen = mode.startswith("static")
    if (
        len(win) != count
        or bool(s["frozen"]) != frozen
        or s["mask"] != (255 if count and not frozen else 0)
    ):
        raise RuntimeError((mode, s, win))
    if bool(s["suspended"]) != (mode == "sleep"):
        raise RuntimeError("suspension changed")
    return s


def series(dest, mode, warmup, seconds, guard=None):
    with Session(
        dest,
        passthrough=mode.endswith("pass") or mode == "mirror",
        mirror=mode == "mirror",
        passive_detail=mode == "detail",
        material="glass" if mode == "glass" else "classic",
    ) as app:
        app.fixture(2)
        time.sleep(2.3)
        if mode.startswith("static"):
            if not app.state()["cpu"]:
                raise RuntimeError("no initial data")
            app.fixture(1)
        elif mode == "hidden":
            app.event(6)
        elif mode == "sleep":
            app.event(10, 6)
        elif mode == "mirror":
            app.send(-2, 2)
        elif mode == "detail":
            app.event(18)
        time.sleep(warmup)
        if guard:
            guard()
        before = check(app, mode)
        samples = []
        activity = [gpu()]
        observer = usage(os.getpid())
        children = os.times()
        wall = time.time()
        initial = previous = usage(app.proc.pid)
        t0 = last = time.monotonic()
        with (dest / "usage.csv").open("x") as handle:
            writer = None
            for second in range(1, seconds + 1):
                time.sleep(max(0, t0 + second - time.monotonic()))
                now = usage(app.proc.pid)
                t = time.monotonic()
                dt = t - last
                if not 0.5 < dt < 1.5:
                    raise RuntimeError(f"discontinuous clock: {dt}")
                if second % 15 == 0:
                    if guard:
                        guard()
                    activity.append(gpu())
                row = dict(
                    second=second,
                    seconds=dt,
                    cpu=100 * (now["cpu_s"] - previous["cpu_s"]) / dt,
                    gpu=activity[-1] if second % 15 == 0 else None,
                    **now,
                )
                if writer is None:
                    writer = csv.DictWriter(handle, fieldnames=row)
                    writer.writeheader()
                writer.writerow(row)
                if second % 15 == 0:
                    handle.flush()
                samples.append(row)
                last, previous = t, now
        elapsed = last - t0
        after = check(app, mode)
        now_children = os.times()
        child_cpu = (
            now_children.children_user
            + now_children.children_system
            - children.children_user
            - children.children_system
        )
        frames = after["draws"] - before["draws"]
        ticks = after["samples"] - before["samples"]
        limit = 0.3 if before["frozen"] else 0.5 if mode.startswith("daily") else None
        cpu = (now["cpu_s"] - initial["cpu_s"]) * 100 / elapsed
        fps = [r["footprint"] for r in samples]
        cpus = [r["cpu"] for r in samples]
        stopped = not before["mask"]
        issues = []
        if abs((time.time() - wall) - elapsed) > 2:
            issues.append("wall clock gap")
        if limit and cpu >= limit:
            issues.append("cpu")
        if (
            mode in ("daily", "daily-pass", "mirror", "glass")
            and p95(fps) >= 50_000_000
        ):
            issues.append("footprint")
        if stopped:
            if (
                frames
                or ticks
                or before["watch"]
                or after["watch"]
                or after["reads"] != before["reads"]
            ):
                issues.append("inactive")
        elif (
            abs(seconds - ticks) > 2 or after["reads"] <= before["reads"] or frames < 1
        ):
            issues.append("no updates")
        result = {
            "mode": mode,
            "started": time.ctime(wall),
            "power": output("pmset", "-g", "batt").splitlines()[0],
            "child_cpu": child_cpu * 100 / elapsed,
            "seconds": elapsed,
            "warmup": warmup,
            "cpu": cpu,
            "p95": p95(cpus),
            "maximum": max(cpus),
            "footprint": p95(fps),
            "rss": p95([r["rss"] for r in samples]),
            "frames": frames,
            "ticks": ticks,
            "irq_s": (now["irq"] - initial["irq"]) / elapsed,
            "idle_s": (now["idle"] - initial["idle"]) / elapsed,
            "energy_mj": (now["energy_nj"] - initial["energy_nj"]) / 1e6,
            "observer_cpu": (usage(os.getpid())["cpu_s"] - observer["cpu_s"])
            * 100
            / elapsed,
            "system_gpu": statistics.mean(activity)
            if all(x is not None for x in activity)
            else None,
            "issues": issues,
        }
    (dest / "result.json").write_text(
        json.dumps({"result": result, "before": before, "after": after}, indent=2)
    )
    return result


def run(opts):
    opts.out.mkdir(parents=True)
    meta = env()
    (opts.out / "host.json").write_text(json.dumps(meta, indent=2))
    assert meta["screens_maxHz"].startswith("1 "), meta
    results = []
    bad = []
    for i in range(1, opts.rounds + 1):
        for mode in opts.cases:
            name = f"{mode}-{i}"
            print(time.ctime(), name, flush=True)
            try:
                result = series(opts.out / name, mode, opts.warmup, opts.seconds)
                if result["issues"]:
                    bad.append(name)
                results.append(dict(round=i, **result))
                print(result, flush=True)
            except (OSError, AssertionError, RuntimeError, sp.SubprocessError) as exc:
                bad.append(name)
                print("ERROR", name, repr(exc), flush=True)
            (opts.out / "summary.json").write_text(
                json.dumps({"rows": results, "failed": bad}, indent=2)
            )
    if bad:
        sys.exit(str(bad))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=BIN / "bench")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--warmup", type=int, default=120)
    parser.add_argument("--seconds", type=int, default=600)
    parser.add_argument("--cases", nargs="+", choices=MODES, default=MODES)
    run(parser.parse_args())
