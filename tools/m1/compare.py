"""Compare real M1 samples against a second process (reference.c)."""

import argparse
import csv
import json
import math
import statistics
from pathlib import Path


def pairs(rows):
    # macOS Command Line Tools still ships Python 3.9.
    for index in range(1, len(rows)):
        yield rows[index - 1], rows[index]


def read(file):
    with file.open(newline="") as f:
        return [list(map(float, r)) for r in csv.reader(f)]


def delta(x, y):
    # The independent reference uses wrapping 32-bit BSD counters.
    return (y - x) % (2**32)


def compare(profile, minutes):
    samples, ref = (read(profile / name) for name in ("trace.csv", "ref.csv"))
    if len(samples) < minutes * 60 + 1:
        raise ValueError("incomplete trace")
    samples = samples[: minutes * 60 + 1]
    if (
        min(b[0] - a[0] for a, b in pairs(samples)) < 0.5
        or max(b[0] - a[0] for a, b in pairs(samples)) > 1.5
    ):
        raise ValueError("sampling clock discontinuity")
    if not all(math.isfinite(v) and v >= 0 for row in samples[1:] for v in row):
        raise ValueError("missing data after warm-up")
    rows = []
    for i in range(minutes):
        window = samples[60 * i : 60 * (i + 1) + 1]
        left, right = [
            min(range(len(ref)), key=lambda n: abs(ref[n][0] - t))
            for t in (window[0][0], window[-1][0])
        ]
        base, end = ref[left], ref[right]
        skew = max(abs(base[0] - window[0][0]), abs(end[0] - window[-1][0]))
        if skew > 0.55 or left >= right:
            raise ValueError("missing aligned reference")
        ticks = [delta(base[j], end[j]) for j in range(1, 5)]
        cpu_ref = 100 * (1 - ticks[2] / sum(ticks))
        cpu = statistics.mean(r[1] for r in window[1:])
        diffs = [
            abs(s[2] - min(ref[left : right + 1], key=lambda v: abs(s[0] - v[0]))[5])
            for s in window[1:]
        ]
        result = {
            "minute": i + 1,
            "skew_s": skew,
            "cpu": cpu,
            "ref_cpu": cpu_ref,
            "cpu_gap_pp": abs(cpu - cpu_ref),
            "memory_gap_pp_mean": statistics.mean(diffs),
            "memory_gap_pp_max": max(diffs),
        }
        for column, name in [(3, "down"), (4, "up")]:
            got = sum(b[column] * (b[0] - a[0]) for a, b in pairs(window))
            expected = sum(
                delta(a[column + 3], b[column + 3])
                for a, b in zip(ref[left:right], ref[left + 1 : right + 1])
            )
            result[name + "_bytes"] = round(got)
            result["ref_" + name + "_bytes"] = expected
            result[name + "_gap_pct"] = 100 * abs(got - expected) / max(expected, 1)
        rows.append({k: round(v, 5) for k, v in result.items()})
    return {
        "duration_s": samples[-1][0] - samples[0][0],
        "samples": len(samples),
        "draws": samples[-1][-1] - samples[0][-1],
        "windows": rows,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("profile", type=Path)
    parser.add_argument("--minutes", type=int, default=30)
    print(json.dumps(compare(**vars(parser.parse_args())), indent=2))
