"""Measure a single M1 PID without sending input or waking its render loop."""

import argparse
import json
import runpy
import time
from pathlib import Path

bench = runpy.run_path(str(Path(__file__).resolve().parents[1] / "bench/run.py"))
read, p95 = bench["read"], bench["p95"]
parser = argparse.ArgumentParser()
parser.add_argument("pid", type=int)
parser.add_argument("seconds", type=int)
parser.add_argument("--warmup", type=int, default=0)
args = parser.parse_args()
if args.seconds <= 0 or args.warmup < 0:
    parser.error("invalid measurement interval")
time.sleep(args.warmup)
initial = prior = read(args.pid)
cpu, mem, rss = [], [], []
for step in range(1, args.seconds + 1):
    time.sleep(max(0, initial[0] + step - time.monotonic()))
    now = read(args.pid)
    dt = now[0] - prior[0]
    if not 0.5 < dt < 1.5:
        raise RuntimeError("clock discontinuity")
    cpu.append((now[1] - prior[1]) * 100 / dt)
    mem.append(now[4])
    rss.append(now[5])
    prior = now
span = prior[0] - initial[0]
print(
    json.dumps(
        {
            "duration": span,
            "warmup": args.warmup,
            "mean_cpu_pct": (prior[1] - initial[1]) * 100 / span,
            "cpu_p95": p95(cpu),
            "peak_cpu_pct": max(cpu),
            "footprint_p95_bytes": p95(mem),
            "max_footprint_bytes": max(mem),
            "rss_p95_bytes": p95(rss),
            "irq_per_sec": (prior[2] - initial[2]) / span,
        },
        indent=2,
    )
)
