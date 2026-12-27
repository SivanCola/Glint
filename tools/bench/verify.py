"""Recompute M0 summary numbers from per-second records and check the acceptance gates."""

import argparse
import csv
import json
import math
from pathlib import Path


def require(check, message):
    if not check:
        raise ValueError(message)


def summarize(folder, optimized, lock_only=False):
    redraws = []
    rounds = 1 if lock_only else 3
    meta = json.loads((folder / "meta.json").read_text())
    require(
        (meta["warmup"], meta["seconds"], meta["rounds"]) == (120, 600, rounds),
        "not a full run",
    )
    modes = ["lock"] if lock_only else ["hide", "lock", "edit", "demo"]
    require(meta["modes"] == modes, "incomplete scenarios")
    labels = {"hide": "隐藏", "lock": "锁定", "edit": "调整", "demo": "1 Hz 模拟"}
    for index in range(1, rounds + 1):
        summary = json.loads((folder / f"round-{index}.json").read_text())
        with (folder / f"round-{index}.csv").open(newline="") as f:
            records = list(csv.DictReader(f))
        require(
            len(records) == len(modes) * 600, f"round {index}: unexpected record count"
        )
        for mode in modes:
            rows = [row for row in records if row["mode"] == mode]
            label = f"{folder.name}/{index}/{mode}"
            require(
                [int(row["second"]) for row in rows] == list(range(1, 601)),
                label + " time order",
            )
            totals = summary[mode]
            times = [float(r["elapsed_s"]) for r in rows]
            require(
                all(0.5 < t < 1.5 for t in times) and abs(sum(times) - 600) < 0.5,
                label + " clock",
            )
            for key, source in [
                ("cpu", "cpu_percent"),
                ("irq_per_s", "irq_wakes_s"),
                ("idle_per_s", "idle_wakes_s"),
            ]:
                values = [float(r[source]) for r in rows]
                require(
                    all(math.isfinite(v) and v >= 0 for v in values),
                    label + " invalid rates",
                )
                avg = sum(v * t for v, t in zip(values, times)) / sum(times)
                require(abs(avg - totals[key]) < 0.00001, label + " " + key)
            for key, source in [
                ("footprint_p95", "footprint_bytes"),
                ("rss_p95", "resident_bytes"),
                ("cpu_p95", "cpu_percent"),
            ]:
                values = sorted(float(row[source]) for row in rows)
                require(abs(values[569] - totals[key]) < 0.00001, label + " " + key)
            if optimized:
                if mode in ("hide", "lock"):
                    if totals["frames"] != 0:
                        redraws.append(
                            f"{label} unexpected redraws: {totals['frames']}"
                        )
                    require(totals["cpu"] < 0.3, label + " idle CPU")
                if mode in ("lock", "demo"):
                    require(totals["backend"] == "Cpu", label + " unexpected renderer")
                    require(totals["footprint_p95"] < 50_000_000, label + " footprint")
                if mode == "demo":
                    require(totals["cpu"] < 0.5, label + " demo CPU")
            if mode == "demo":
                require(abs(totals["frames"] - 600) <= 2, label + " cadence")
            print(
                f"| {index} | {labels[mode]} | {totals['cpu']:.4f} | {totals['cpu_p95']:.4f} | {totals['footprint_p95'] / 1e6:.2f} | {totals['rss_p95'] / 1e6:.2f} | {totals['irq_per_s']:.2f} | {totals['frames']} |"
            )

    if redraws:
        raise SystemExit("\n".join(redraws))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument(
        "--lock-only",
        action="store_true",
        help="one independent 600 s lock-only diagnostic",
    )
    group.add_argument(
        "--reference",
        action="store_true",
        help="validate reference data without applying the optimized budgets",
    )
    args = parser.parse_args()
    print(
        "| 轮次 | 模式 | CPU 均值 % | CPU P95 % | Footprint P95 MB | RSS P95 MB | 中断唤醒/秒 | 绘制帧数 |"
    )
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    summarize(args.folder, not args.reference, args.lock_only)
