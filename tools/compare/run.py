"""Collect 60 consecutive intervals per workload. All captures stay in target/."""

import argparse
import contextlib
import os
import subprocess as sp
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "m4c"))
from session import BIN, Session


@contextlib.contextmanager
def workload(mode, folder):
    with (folder / "work.log").open("w") as log:
        command = {
            "compile": [sys.executable, __file__, "--compiler", str(folder)],
            "download": [sys.executable, __file__, "--chunks"],
            "single": [
                "curl",
                "--fail",
                "--silent",
                "--show-error",
                "--limit-rate",
                "300k",
                "--max-time",
                "90",
                "-o",
                os.devnull,
                "https://speed.cloudflare.com/__down?bytes=25165824",
            ],
            "video": [BIN / "movie", "docs/m4b/materials.mp4"],
        }.get(mode)
        if not command:
            yield
            return
        proc = sp.Popen(command, stdout=log, stderr=log, start_new_session=True)
        try:
            time.sleep(2)
            yield
            assert proc.poll() is None, (mode, proc.returncode)
        finally:
            if proc.poll() is None:
                os.killpg(proc.pid, 15)
                proc.wait(timeout=6)
        lines = (folder / "work.log").read_text().splitlines()
        if mode == "download":
            assert len(lines) >= 45 and all(x == "393216" for x in lines), lines[-3:]
        if mode == "compile":
            assert len(lines) > 3 and lines[-1].isdigit(), lines[-2:]
        if mode == "video":
            assert len(set(lines)) >= 50, lines[-2:]


def collect(folder, mode):
    folder.mkdir()
    with workload(mode, folder), (folder / "reference.csv").open("w") as out:
        ref = sp.Popen([BIN / "ref"], stdout=out)
        try:
            with Session(folder / "app", raw=True) as app:
                app.fixture(7)
                app.fixture(2)
                for _ in range(61):
                    app.read("DATA", 5)
                time.sleep(0.35)
                assert app.state()["mask"] == 255
                assert ref.poll() is None
        finally:
            ref.terminate()
            ref.wait(timeout=5)
    (folder / "complete").touch()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--compiler", type=Path)
    parser.add_argument("--chunks", action="store_true")
    parser.add_argument("--out", type=Path, default=BIN / "accuracy")
    parser.add_argument(
        "--cases",
        nargs="+",
        choices=["idle", "compile", "video", "download", "single"],
        default=["idle", "compile", "video"],
    )
    args = parser.parse_args()
    if args.chunks:
        # Bound total transfer, pace independent responses even behind buffering proxies.
        for _ in range(75):
            t = time.monotonic()
            sp.run(
                [
                    "curl",
                    "-fsS",
                    "--max-time",
                    "6",
                    "--retry",
                    "1",
                    "-o",
                    os.devnull,
                    "-w",
                    "%{size_download}\n",
                    "https://speed.cloudflare.com/__down?bytes=393216",
                ],
                check=True,
            )
            time.sleep(max(0, 1 - (time.monotonic() - t)))
        sys.exit(0)
    if args.compiler:
        for i in range(5000):
            sp.run(
                [
                    "rustc",
                    "--edition=2024",
                    "--crate-type=lib",
                    "-O",
                    "--emit=obj",
                    "crates/metrics/src/lib.rs",
                    "-o",
                    args.compiler / "metrics.o",
                ],
                check=True,
            )
            print(i, flush=True)
        sys.exit(0)
    args.out.mkdir(parents=True, exist_ok=True)
    sp.run(
        ["clang", "-Wall", "-Werror", "tools/compare/reference.c", "-o", BIN / "ref"],
        check=True,
    )
    if "video" in args.cases:
        sp.run(
            ["swiftc", "-O", "tools/compare/movie.swift", "-o", BIN / "movie"],
            check=True,
        )
    errors = []
    for i in range(1, 4):
        for mode in args.cases:
            path = args.out / f"{mode}-{i}"
            print(time.ctime(), path, flush=True)
            try:
                collect(path, mode)
            except (OSError, AssertionError, RuntimeError, sp.SubprocessError) as exc:
                errors.append(str(path))
                print("FAIL", path, repr(exc), flush=True)
    if errors:
        sys.exit(str(errors))
