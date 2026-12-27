"""M0 macOS process benchmark. Run from the workspace root after a release build."""

import argparse
import csv
import ctypes as c
import hashlib
import json
import math
import os
import select
import shutil
import subprocess
import time
from contextlib import ExitStack, contextmanager
from pathlib import Path

LIB = c.CDLL("/usr/lib/libSystem.B.dylib", use_errno=True)
TIMEBASE = (c.c_uint32 * 2)()
if LIB.mach_timebase_info(c.byref(TIMEBASE)) or not all(TIMEBASE):
    raise RuntimeError("missing mach timebase")
SECONDS = TIMEBASE[0] / TIMEBASE[1] / 1e9
BINARY = Path("target/release/glint-m0")
MODES = {"hide": "Hidden", "lock": "Locked", "edit": "Edit", "demo": "Demo"}


class Usage(c.Structure):
    # SDK sys/resource.h, struct rusage_info_v0
    _fields_ = [("uuid", c.c_ubyte * 16)] + [
        (key, c.c_uint64)
        for key in [
            "user",
            "system",
            "idle",
            "irq",
            "pageins",
            "wired",
            "resident",
            "footprint",
            "start",
            "exit",
        ]
    ]


def read(pid):
    u = Usage()
    if LIB.proc_pid_rusage(pid, 0, c.byref(u)):
        raise OSError(c.get_errno(), "proc_pid_rusage")
    return (
        time.monotonic(),
        (u.user + u.system) * SECONDS,
        u.irq,
        u.idle,
        u.footprint,
        u.resident,
    )


def status(proc, mode):
    print("status", file=proc.stdin, flush=True)
    if not select.select([proc.stdout], [], [], 8)[0]:
        raise RuntimeError("panel status timeout")
    line = proc.stdout.readline().strip()
    if not line.startswith("M0 " + MODES[mode] + " "):
        raise RuntimeError(f"unexpected mode: {line}")
    _, _, frames, window, backend = line.split(" ", 4)
    if not int(frames) or not int(window) or backend == "None":
        raise RuntimeError(f"missing native panel: {line}")
    return int(frames), backend


@contextmanager
def panel(binary, x, y):
    proc = subprocess.Popen(
        [binary, str(x), str(y)],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    )
    try:
        yield proc
    finally:
        if proc.poll() is None:
            proc.stdin.close()
            try:
                proc.wait(timeout=4)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=4)
        proc.stdout.close()


def p95(values):
    return sorted(values)[math.ceil(0.95 * len(values)) - 1]


def measure(options, run):
    modes = options.modes
    with ExitStack() as stack:
        procs = {
            m: stack.enter_context(panel(options.binary, options.x, 46 + 56 * i))
            for i, m in enumerate(modes)
        }
        time.sleep(3)
        for m, p in procs.items():
            print(m, file=p.stdin, flush=True)
        time.sleep(options.warmup)
        start = {m: status(p, m) for m, p in procs.items()}
        samples = {m: [] for m in modes}
        before = {m: read(p.pid) for m, p in procs.items()}
        t0 = time.monotonic()
        with (options.out / f"round-{run}.csv").open("x", newline="") as out:
            writer = csv.writer(out, lineterminator="\n")
            writer.writerow(
                [
                    "mode",
                    "second",
                    "elapsed_s",
                    "cpu_percent",
                    "irq_wakes_s",
                    "idle_wakes_s",
                    "footprint_bytes",
                    "resident_bytes",
                ]
            )
            for i in range(1, options.seconds + 1):
                time.sleep(max(0, t0 + i - time.monotonic()))
                for m, p in procs.items():
                    old = before[m]
                    current = before[m] = read(p.pid)
                    dt = current[0] - old[0]
                    if not 0.5 < dt < 1.5:
                        raise RuntimeError(f"invalid sample interval {dt}")
                    rates = [(current[j] - old[j]) / dt for j in (1, 2, 3)]
                    row = [dt, rates[0] * 100, *rates[1:], *current[4:]]
                    samples[m].append(row)
                    writer.writerow([m, i, *[round(x, 7) for x in row]])
                if i % 30 == 0:
                    out.flush()
        results = {}
        for m, p in procs.items():
            frames, backend = status(p, m)
            dt, cpu, irq, idle, footprint, rss = zip(*samples[m])

            def avg(v, dt=dt):
                return sum(x * t for x, t in zip(v, dt)) / sum(dt)

            draws = frames - start[m][0]
            results[m] = {
                "seconds": sum(dt),
                "cpu": avg(cpu),
                "cpu_p95": p95(cpu),
                "cpu_max": max(cpu),
                "irq_per_s": avg(irq),
                "idle_per_s": avg(idle),
                "frames": draws,
                "footprint_p95": p95(footprint),
                "rss_p95": p95(rss),
                "backend": backend,
            }
            if m == "demo" and abs(draws - options.seconds) > 2:
                raise RuntimeError(f"demo cadence invalid {draws}")
        return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--x", type=int, default=64)
    parser.add_argument("--warmup", type=int, default=120)
    parser.add_argument("--seconds", type=int, default=600)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--modes", nargs="+", choices=MODES, default=list(MODES))
    args = parser.parse_args()
    if (
        min(args.rounds, args.seconds) < 1
        or args.warmup < 0
        or len(set(args.modes)) != len(args.modes)
    ):
        parser.error("Use positive durations, nonnegative warmup and distinct modes")
    args.out.mkdir(parents=True, exist_ok=False)
    args.binary = Path("target/m0") / ("monitor-" + str(time.time_ns()))
    args.binary.parent.mkdir(exist_ok=True)
    shutil.copy2(BINARY, args.binary)
    digest = hashlib.sha256(args.binary.read_bytes()).hexdigest()
    meta = {
        "sha256": digest,
        "timebase": list(TIMEBASE),
        "start": time.ctime(),
        "panel_x": args.x,
        "metal_only": "MONITOR_METAL_ONLY" in os.environ,
        "warmup": args.warmup,
        "seconds": args.seconds,
        "rounds": args.rounds,
        "modes": args.modes,
    }
    (args.out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    try:
        for r in range(1, args.rounds + 1):
            if digest != hashlib.sha256(args.binary.read_bytes()).hexdigest():
                raise RuntimeError("binary changed during test")
            print(time.ctime(), "starting", r, flush=True)
            data = measure(args, r)
            report = json.dumps(data, indent=2)
            print(report, flush=True)
            (args.out / f"round-{r}.json").write_text(report + "\n")
    finally:
        args.binary.unlink(missing_ok=True)
