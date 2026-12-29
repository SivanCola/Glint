"""Align independent monotonic clocks and recalculate the native observations."""

import argparse
import csv
import json
import math
import re
import statistics
import struct
from collections import defaultdict
from pathlib import Path


def nearest(rows, t):
    return min(rows, key=lambda row: abs(row[0] - t))


def pct_gap(a, b):
    if not b:
        return 0 if not a else None
    return 100 * abs(a - b) / b


def analyze(folder):
    with (folder / "reference.csv").open() as stream:
        ref = [list(map(int, r)) for r in csv.reader(stream)]
    groups = defaultdict(list)
    extras = defaultdict(list)
    for line in (folder / "app/probe.log").read_text().splitlines():
        if not line:
            continue
        parts = line.split()
        if parts[0] in ("PAGES", "DATA", "GPU"):
            groups[parts[0]].append([int(parts[1]), *map(float, parts[2:])])
        elif parts[0] == "SMC":
            # Rust prints shortest round-trip f32 strings. Restore the binary precision.
            value = struct.unpack("f", struct.pack("f", float(parts[3])))[0]
            groups[parts[2]].append([int(parts[1]), value])
        elif parts[0] == "EXTRA":
            extras[parts[2]].append((int(parts[1]), line.split(None, 3)[3]))
    data = groups["DATA"][:61]
    assert (folder / "complete").exists() and len(data) == 61
    assert all(math.isfinite(x) for row in data for x in row)
    start, end = data[0][0], data[-1][0]
    duration = (end - start) * 1e-9
    left, right = nearest(ref, start), nearest(ref, end)
    refs = ref[ref.index(left) : ref.index(right) + 1]
    assert (
        59.85 < duration < 60.15
        and max(b[0] - a[0] for a, b in zip(refs, refs[1:])) < 200_000_000
    )
    assert len({r[7] for r in refs}) == 1 and left[7] > 0
    weight = [(b[0] - a[0]) * 1e-9 for a, b in zip(data, data[1:])]
    assert min(weight) > 0.5 and max(weight) < 1.5
    skew = max(abs(start - left[0]), abs(end - right[0])) / 1e6
    assert skew <= 80
    ticks = [(right[i] - left[i]) % (2**32) for i in range(1, 5)]
    cpu_ref = 100 * (1 - ticks[2] / sum(ticks))
    cpu = sum(dt * s[1] for dt, s in zip(weight, data[1:])) / duration
    gaps = {
        "cpu": sum(s[1] < 0 for s in data[1:]),
        "network": sum(min(s[3:5]) < 0 for s in data[1:]),
        "memory": sum(s[2] < 0 for s in data),
        "pressure": sum(not s[-1] for s in data),
    }
    summary = {
        "case": folder.name,
        "seconds": duration,
        "skew_ms": skew,
        "cpu": cpu,
        "reference_cpu": cpu_ref,
        "cpu_gap_pp": abs(cpu - cpu_ref),
    }
    failures = []
    if summary["cpu_gap_pp"] > 3:
        failures.append("cpu")
    for index, label in [(3, "down"), (4, "up")]:
        amount = round(sum(dt * s[index] for dt, s in zip(weight, data[1:])))
        actual = sum(
            (b[index + 2] - a[index + 2]) % (2**32) for a, b in zip(refs, refs[1:])
        )
        gap = pct_gap(amount, actual)
        summary.update({label: amount, "ref_" + label: actual, label + "_gap_pct": gap})
        if folder.name.startswith("download") and (gap is None or gap > 3):
            failures.append(label)
    if folder.name.startswith("download") and summary["down"] < 15_000_000:
        failures.append("insufficient traffic")
    aligned = []

    def compare(t, name, value, expected, limit, ts):
        diff = abs(value - expected)
        lag = abs(ts - t) / 1e6
        aligned.append(
            {
                "ns": t,
                "metric": name,
                "app": value,
                "reference": expected,
                "error": diff,
                "lag_ms": lag,
            }
        )
        if not math.isfinite(diff) or (limit is not None and diff > limit) or lag > 100:
            failures.append(name)

    compare(end, "cpu_window_pp", cpu, cpu_ref, 3, right[0])
    for label in ("up", "down"):
        compare(
            end,
            label + "_bytes",
            summary[label],
            summary["ref_" + label],
            None,
            right[0],
        )
    for t, _, percent, _, _, used, total, a, w, c, pressure in data:
        ts, physical, size, *pages = nearest(groups["PAGES"], t)
        nbytes = sum(pages) * size
        compare(t, "memory_bytes", used, nbytes, 0, ts)
        compare(
            t,
            "components",
            int([a, w, c, total] == [*(p * size for p in pages), physical]),
            1,
            0,
            ts,
        )
        compare(t, "memory_pp", round(percent), 100 * nbytes / physical, 0.5, ts)
        sample = nearest(refs, t)
        compare(t, "pressure", pressure, sample[8], 0, sample[0])
    for kind, count in (("Gpu", 60), ("Temperature", 20), ("Fan", 20), ("Disk", 2)):
        # A worker can finish just after the coincident CPU tick. Assign
        # each observation to one tick in (0,60], never double-count endpoints.
        slots = {}
        late = 0
        for t, s in extras[kind]:
            index = min(range(len(data)), key=lambda i: abs(data[i][0] - t))
            if not index or abs(data[index][0] - t) > 100_000_000:
                continue
            if index in slots:
                failures.append("duplicate " + kind)
            slots[index] = (t, s)
            late = max(late, abs(t - data[index][0]))
        summary["alignment_ms_" + kind] = late / 1e6
        series = [(t, s) for t, s in slots.values() if s.startswith("Ok(")]
        gaps[kind] = max(0, count - len(series))
        if kind in ("Temperature", "Fan", "Disk") and len(series) > count:
            failures.append("cadence " + kind)
        for t, s in series:

            def field(key, source=s):
                return float(re.search(key + r": ([\d.]+)", source)[1])

            if kind == "Gpu":
                ts, percent = nearest(groups["GPU"], t)
                compare(t, "gpu_pp", field("percent"), percent, 0, ts)
            elif kind == "Disk":
                item = nearest(refs, t)
                compare(t, "disk_total", field("total"), item[9], 0, item[0])
                # statfs and NSURL can straddle concurrent APFS writes.
                compare(
                    t, "disk_available", field("available"), item[10], None, item[0]
                )
            elif kind == "Temperature":
                values = [
                    nearest(rows, t)
                    for key, rows in groups.items()
                    if key.startswith(("Te", "Tp"))
                ]
                temps = [
                    v
                    for ts, v in values
                    if abs(t - ts) < 100_000_000 and 10 <= v <= 125
                ]
                ts = min(ts for ts, _ in values)
                compare(t, "sensors", field("count"), len(temps), 0, ts)
                compare(
                    t,
                    "temperature_c",
                    round(field("mean")),
                    statistics.mean(temps),
                    0.5,
                    ts,
                )
                compare(t, "hottest_c", round(field("max")), max(temps), 0.5, ts)
            else:
                ts, n = nearest(groups["FNum"], t)
                compare(t, "fan_count", field("count"), n, 0, ts)
                values = [nearest(groups[f"F{i}Ac"], t) for i in range(int(n))]
                rpm = list(map(float, re.findall(r"Some\(([\d.]+)\)", s)))
                if len(rpm) != n:
                    failures.append("missing fan")
                for i, (value, (ts, raw)) in enumerate(zip(rpm, values)):
                    compare(t, f"fan{i}_rpm", round(value), raw, 1, ts)
                if rpm:
                    compare(
                        t,
                        "fan_max_rpm",
                        round(max(rpm)),
                        max(v for _, v in values),
                        1,
                        ts,
                    )
    with (folder / "aligned.csv").open("w") as out:
        writer = csv.DictWriter(out, fieldnames=aligned[0])
        writer.writeheader()
        writer.writerows(aligned)
    for name in sorted({r["metric"] for r in aligned}):
        summary["max_" + name] = max(r["error"] for r in aligned if r["metric"] == name)
    summary["missing"] = gaps
    summary["missing_pct"] = (
        sum(gaps.values()) * 100 / (60 * 2 + 61 * 2 + 60 + 20 * 2 + 2)
    )
    if any(gaps.values()):
        failures.append("missing")
    summary["issues"] = sorted(set(failures))
    return summary


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("path", type=Path)
    args = parser.parse_args()
    results = []
    for complete in sorted(args.path.glob("*/complete")):
        row = analyze(complete.parent)
        print(
            row["case"],
            *(
                round(row[key], 4) if row[key] is not None else "n/a"
                for key in ("cpu_gap_pp", "down_gap_pct", "up_gap_pct", "missing_pct")
            ),
            row["issues"],
        )
        results.append(row)
    (args.path / "comparison.json").write_text(json.dumps(results, indent=2))
    if not results or any(r["issues"] for r in results):
        raise SystemExit(1)
