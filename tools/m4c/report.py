"""Create a local progress report. Never count a partial run as a completed gate."""

import argparse
import csv
import json
import statistics
import sys
import time
from pathlib import Path

from session import BIN

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "compare"))
from analyze import analyze, nearest

MODES = {
    "static": "静态交互",
    "static-pass": "静态穿透",
    "daily": "全采集交互",
    "daily-pass": "全采集穿透",
    "hidden": "隐藏",
    "sleep": "模拟睡眠",
    "mirror": "双窗",
    "glass": "液态玻璃",
    "detail": "详情",
}
CASES = {"idle": "空闲", "compile": "编译", "download": "持续下载", "video": "视频播放"}


def load(path):
    return json.loads(path.read_text()) if path.exists() else {}


def summarize():
    result = []
    volume = BIN / "volume.log"
    volumes = (
        [
            list(map(int, line.split()))
            for line in volume.read_text().splitlines()
            if len(line.split()) == 3
        ]
        if volume.exists()
        else []
    )
    for case, label in CASES.items():
        for i in range(1, 4):
            name = f"{case}-{i}"
            path = BIN / "accuracy" / name
            if case == "download" and (BIN / "chunks").exists():
                path = BIN / "chunks" / name
            if not (path / "complete").exists():
                continue
            row = analyze(path)
            with (path / "aligned.csv").open() as file:
                comparisons = list(csv.DictReader(file))
            matched = []
            for sample in comparisons:
                if not volumes or sample["metric"] != "disk_available":
                    continue
                t = int(sample["ns"])
                ns, total, free = nearest(volumes, t)
                if abs(t - ns) < 150_000_000:
                    matched.append((float(sample["app"]), free, abs(t - ns) / 1e6))
                    if total != int(
                        next(
                            float(x["app"])
                            for x in comparisons
                            if x["metric"] == "disk_total"
                        )
                    ):
                        row["issues"].append("NSURL capacity")
            row["foundation"] = matched
            row["case"] = label + str(i)
            result.append(row)
    return result


def render(rows=None):
    if rows is None:
        rows = summarize()
    perf = load(BIN / "bench/summary.json")
    tests = perf.get("rows", [])
    record = load(BIN / "soak/progress.json")
    soak = load(BIN / "soak/summary.json")
    duration = record.get("seconds", 0)
    finished = soak.get("full") and not soak.get("monotone")
    exc = BIN / "soak.log"
    interrupted = exc.exists() and "Traceback" in exc.read_text()
    interrupted = interrupted or load(BIN / "soak-job.json").get("state") == "error"
    stages = (
        "已中断"
        if interrupted
        else "计时完成"
        if finished
        else "短测结束"
        if soak and not soak.get("full")
        else "进行中"
        if record
        else "待启动"
    )
    accepted = sum(not r["issues"] for r in rows)
    standard = [
        r
        for r in tests
        if r["warmup"] >= 120 and r["seconds"] >= 599.5 and not r["issues"]
    ]
    report = [
        "# 灵犀 Glint · M4C 本机验证进度",
        "",
        time.strftime("%Y-%m-%d %H:%M:%S %Z"),
        "",
        f"- 精度合格 {accepted}/12 轮。完成 {len(rows)} 轮。",
        f"- 性能合格 {len(standard)}/27 轮。完成 {len(tests)} 轮。异常 {perf.get('failed', [])}。",
        f"- 长稳{stages}，已记录 {duration / 3600:.3f} / 24 小时，故障循环 {record.get('cycles', 0)} 次。",
        "",
        "## 精度",
        "",
        "| 场景 | CPU / 参考 % | 差异（百分点） | 接收 / 参考 B | 发送 / 参考 B | 缺样 % | 异常 |",
        "|---|---:|---:|---:|---:|---:|---|",
    ]
    for r in rows:
        report.append(
            f"| {r['case']} | {r['cpu']:.3f} / {r['reference_cpu']:.3f} | {r['cpu_gap_pp']:.4f} | {r['down']} / {r['ref_down']} | {r['up']} / {r['ref_up']} | {r['missing_pct']:.3f} | {', '.join(r['issues']) or '无'} |"
        )
    report += [
        "",
        "## 进程性能",
        "",
        "| 场景 | 轮 | CPU 平均 % | P95 % | 最大 % | 物理内存 P95 MB | RSS P95 MB | 中断唤醒 / 秒 | 绘制次数 | 能量 mJ | 整机 GPU % |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for r in tests:
        report.append(
            f"| {MODES[r['mode']]} | {r['round']} | {r['cpu']:.3f} | {r['p95']:.3f} | {r['maximum']:.3f} | {r['footprint'] / 1e6:.2f} | {r['rss'] / 1e6:.2f} | {r['irq_s']:.3f} | {r['frames']} | {r['energy_mj']:.2f} | {round(r['system_gpu'], 2) if r['system_gpu'] is not None else '无'} |"
        )
    report += [
        "",
        "## 长稳趋势",
        "",
        "仅统计唤醒且正常订阅的稳态记录。首尾各取最多 60 条的中位数。",
        "",
        "| 项目 | 首段 | 尾段 | 最大 |",
        "|---|---:|---:|---:|",
    ]
    trend = {}
    resources = BIN / "soak/resources.csv"
    if resources.exists():
        with resources.open() as f:
            snapshots = [
                s
                for s in csv.DictReader(f)
                if s["stage"] == "steady" and s["suspended"] == "0" and s["fds"]
            ]
        if snapshots:
            for k, label in [
                ("threads", "线程"),
                ("ports", "Mach 端口"),
                ("fds", "文件描述符"),
                ("footprint", "物理内存 MB"),
                ("history", "基础历史"),
                ("longest", "最长扩展历史"),
            ]:
                values = [
                    float(s[k]) / (1e6 if k == "footprint" else 1) for s in snapshots
                ]
                first, last = (
                    statistics.median(values[:60]),
                    statistics.median(values[-60:]),
                )
                trend[k] = [first, last, max(values)]
                report.append(
                    f"| {label} | {first:.2f} | {last:.2f} | {max(values):.2f} |"
                )
            report += [
                "",
                f"稳态读数 {len(snapshots)} 份，累计基础采样 {snapshots[-1]['samples']} 次。",
            ]
    for name, title in (("bench", "性能"), ("soak", "长稳")):
        state = load(BIN / f"{name}-job.json")
        if state:
            report.insert(4, f"- {title}任务 {state['message']} · {state['time']}")
    status = BIN / "STATUS.md"
    tmp = status.with_suffix(".tmp")
    tmp.write_text("\n".join(report) + "\n")
    tmp.replace(status)
    (BIN / "results.json").write_text(
        json.dumps(
            {"accuracy": rows, "performance": tests, "soak": soak, "trend": trend},
            ensure_ascii=False,
            indent=2,
        )
    )
    print(*(line for line in report if line.startswith("- ")), sep="\n", flush=True)
    return interrupted or bool(soak)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--watch", action="store_true")
    args = parser.parse_args()
    while True:
        try:
            if render() or not args.watch:
                break
        except json.JSONDecodeError:
            if not args.watch:
                raise
        time.sleep(60)
