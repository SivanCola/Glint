"""One-shot M4C jobs in the logged-in user's launchd domain, outside the checkout."""

import argparse
import csv
import hashlib
import json
import os
import plistlib
import shutil
import subprocess as sp
import sys
import tempfile
import time
import traceback
from pathlib import Path

from session import BIN

TOOLS = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(TOOLS / "bench"), str(TOOLS / "soak")]
import m4c as bench
import report
import run as soak

DOMAIN = f"gui/{os.getuid()}"
ROLES = ("bench", "soak", "report")
BASE = Path.home() / "Library/Application Support/GlintQA"


def save(path, obj):
    temp = path.with_suffix(".tmp")
    temp.write_text(json.dumps(obj, indent=2, ensure_ascii=False))
    temp.replace(path)


def note(role, message, state="running"):
    stamp = time.strftime("%Y-%m-%d %H:%M:%S")
    print(stamp, message, flush=True)
    save(
        BIN / f"{role}-job.json",
        {"state": state, "message": message, "pid": os.getpid(), "time": stamp},
    )


def good_round(folder, mode):
    data = report.load(folder / "result.json")
    if not data:
        return None
    result = data["result"]
    with (folder / "usage.csv").open() as f:
        indices = [int(r["second"]) for r in csv.DictReader(f)]
    if (
        result["mode"] != mode
        or result["warmup"] != 120
        or abs(result["seconds"] - 600) > 0.5
        or indices != list(range(1, 601))
    ):
        raise ValueError(f"not a complete standard run: {folder}")
    return result


def plan():
    for i in range(1, 4):
        for mode in bench.MODES:
            yield i, mode, f"{mode}-{i}"


def seed(source, dest, meta):
    original = report.load(source / "host.json")
    if any(
        original[key] != meta[key]
        for key in ("probe_sha256", "mac", "chip", "rune", "screens_maxHz")
    ):
        raise ValueError("benchmark host or executable differs from previous run")
    dest.mkdir()
    save(dest / "host.json", meta)
    save(dest / "original-host.json", original)
    rows = []
    for i, mode, name in plan():
        prior = source / name
        result = good_round(prior, mode)
        if result:
            (dest / name).mkdir()
            for file in ("result.json", "usage.csv"):
                shutil.copy2(prior / file, dest / name / file)
            rows.append(dict(round=i, **result))
    save(
        dest / "summary.json",
        {
            "rows": rows,
            "failed": [f"{r['mode']}-{r['round']}" for r in rows if r["issues"]],
        },
    )
    return len(rows)


def guard():
    reason = bench.output(str(BIN / "available"))
    if reason != "ready":
        raise InterruptedError(reason)


def measure(smoke):
    out = BIN / "bench"
    summary = report.load(out / "summary.json")
    rows, failed = summary["rows"], summary["failed"]
    done = {(row["round"], row["mode"]) for row in rows}
    todo = [(1, "daily-pass", "smoke")] if smoke else plan()
    for i, mode, name in todo:
        if (i, mode) in done:
            continue
        folder = out / name
        retries = 0
        while True:
            try:
                guard()
                note("bench", f"测量 {name}，已完成 {len(rows)}/27")
                r = bench.series(
                    folder, mode, 15 if smoke else 120, 15 if smoke else 600, guard
                )
                if not smoke:
                    good_round(folder, mode)
                if "wall clock gap" in r["issues"]:
                    raise InterruptedError("wall clock gap")
                rows.append(dict(round=i, **r))
                if r["issues"]:
                    failed.append(name)
                break
            except (InterruptedError, RuntimeError) as exc:
                reason = str(exc)
                if not isinstance(exc, InterruptedError) and not reason.startswith(
                    "discontinuous clock"
                ):
                    raise
                if folder.exists():
                    archive = out / "interrupted"
                    archive.mkdir(exist_ok=True)
                    folder.rename(archive / f"{name}-{time.time_ns()}")
                    retries += 1
                if retries > 5:
                    raise RuntimeError(f"repeated interruptions: {name}") from exc
                note("bench", f"等待单屏解锁后重新测量 {name} ({reason})")
                time.sleep(60)
        save(out / "summary.json", summary)
    if failed or (not smoke and len(rows) != 27):
        raise RuntimeError(f"check benchmark results: {failed}")


def watch(smoke):
    rows = report.load(BIN / "accuracy-summary.json")
    start = time.monotonic()
    while True:
        states = []
        for role in ROLES[:2]:
            rec = report.load(BIN / f"{role}-job.json")
            if not rec and time.monotonic() - start > 90:
                note(role, "任务未启动，请检查日志", "error")
            elif rec.get("state") == "running":
                try:
                    os.kill(rec["pid"], 0)
                except ProcessLookupError:
                    note(role, "进程已中断，保留原始数据", "error")
            states.append(report.load(BIN / f"{role}-job.json").get("state"))
        report.render(rows)
        if all(s in ("done", "error") for s in states):
            shutil.copyfile(BIN / "STATUS.md", BIN / "FINAL.md")
            if "error" in states:
                raise RuntimeError("see individual job logs")
            return
        time.sleep(2 if smoke else 30)


def worker(role, smoke):
    note(role, "正在启动")
    try:
        if role == "report":
            watch(smoke)
        else:
            # An AC-only assertion ends with this worker. Display lock stays enabled.
            with sp.Popen(
                ["/usr/bin/caffeinate", "-s", "-w", str(os.getpid())]
            ) as awake:
                try:
                    if role == "bench":
                        measure(smoke)
                    else:
                        note(role, "单进程连续计时，故障恢复检查已启用")
                        soak.run(BIN / "soak", 20 if smoke else 86400, 1785)
                finally:
                    awake.terminate()
        note(role, "执行完成", "done")
    except BaseException:
        traceback.print_exc()
        note(role, f"未通过，查看 {role}.log", "error")
        raise


def launch(smoke):
    if not smoke and (BIN / "background").exists():
        raise RuntimeError("background run already registered; check its STATUS.md")
    meta = bench.env()
    BASE.mkdir(mode=0o700, parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="test-" if smoke else "run-", dir=BASE))
    print(root, flush=True)
    dst = root / BIN
    dst.mkdir(parents=True)
    for file in ["probe", "list", "usage.dylib"]:
        shutil.copy2(BIN / file, dst / file)
    if hashlib.sha256((dst / "probe").read_bytes()).hexdigest() != meta["probe_sha256"]:
        raise RuntimeError("probe changed")
    sp.run(
        ["swiftc", "-O", "tools/m4c/available.swift", "-o", dst / "available"],
        check=True,
    )
    for file in (
        "tools/m4c/background.py",
        "tools/m4c/session.py",
        "tools/m4c/report.py",
        "tools/bench/m4c.py",
        "tools/soak/run.py",
        "tools/compare/analyze.py",
        "packaging/Info.plist",
    ):
        (root / file).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(file, root / file)
    save(dst / "accuracy-summary.json", report.load(BIN / "results.json")["accuracy"])
    prior = seed(BIN / "bench", dst / "bench", meta)
    print("Retained", prior, "complete rounds", flush=True)
    jobs = {}
    for role in ROLES:
        label = f"local.glint.m4c.{root.name}.{role}"
        args = [sys.executable, "-Bu", "tools/m4c/background.py", "--worker", role]
        if smoke:
            args.append("--smoke")
        log = dst / f"{role}.log"
        plist = {
            "Label": label,
            "ProgramArguments": args,
            "WorkingDirectory": str(root),
            "RunAtLoad": True,
            "StandardOutPath": str(log),
            "StandardErrorPath": str(log),
            "LimitLoadToSessionType": "Aqua",
            "EnvironmentVariables": {
                "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
                "RUNE_CPU_FIRST": "only",
            },
        }
        path = root / f"{role}.plist"
        path.write_bytes(plistlib.dumps(plist))
        sp.run(["plutil", "-lint", path], check=True)
        jobs[role] = f"{DOMAIN}/{label}"
    save(root / "jobs.json", jobs)
    started = []
    try:
        for role in ROLES:
            sp.run(
                ["launchctl", "bootstrap", DOMAIN, root / f"{role}.plist"], check=True
            )
            started.append(role)
        if not smoke:
            (BIN / "background").symlink_to(dst, target_is_directory=True)
    except BaseException:
        for role in started:
            sp.run(["launchctl", "bootout", jobs[role]], check=False)
        raise
    print(jobs, flush=True)


if __name__ == "__main__":
    os.umask(0o077)
    parser = argparse.ArgumentParser()
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--worker", choices=ROLES)
    args = parser.parse_args()
    if args.worker:
        worker(args.worker, args.smoke)
    else:
        launch(args.smoke)
