"""Driver for the M3 local-only diagnostic process."""

import os
import subprocess as sp
import tempfile
import time
from pathlib import Path


class Desktop:
    def __init__(
        self, settings="2 1210 80 false true false false 94 255 false", work=None
    ):
        self.work = work or Path(tempfile.mkdtemp(prefix="m3-desktop.", dir="/tmp"))
        self.settings = self.work / "settings"
        if settings is not None:
            self.settings.write_text(settings)
        self.trace = self.work / "samples.csv"
        self.log = self.work / "events.log"
        self.env = dict(
            os.environ,
            RUNE_MONITOR_TEST_HOME=str(self.work),
            RUNE_MONITOR_TRACE=str(self.trace),
        )
        self.cmd = ["target/m3/diagnostic"]
        self.app = sp.Popen(
            self.cmd, env=self.env, stdin=sp.PIPE, stderr=self.log.open("w"), text=True
        )
        for _ in range(50):
            if self.trace.exists() and self.trace.stat().st_size:
                break
            time.sleep(0.1)
        self.windows()

    def send(self, *command, wait=0.24):
        print(*command, file=self.app.stdin, flush=True)
        time.sleep(wait)

    def event(self, code, detail=0, wait=0.24):
        self.send(-1, code, detail, wait=wait)

    def reopen(self):
        sp.run(self.cmd, env=self.env, stdin=sp.DEVNULL, check=True, timeout=4)
        time.sleep(0.3)

    def windows(self):
        assert self.app.poll() is None, self.log.read_text()[-500:]
        rows = sp.check_output(["target/m3/list", str(self.app.pid)], text=True)
        return [tuple(map(int, row.split())) for row in rows.splitlines()]

    def shot(self, row, path):
        sp.run(["screencapture", "-xo", "-l", str(row[0]), str(path)], check=True)

    def close(self):
        if self.app.poll() is None:
            self.event(8)
            try:
                self.app.wait(timeout=3)
            except sp.TimeoutExpired:
                self.app.terminate()
                self.app.wait(timeout=3)
                raise
        assert self.app.returncode == 0

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()
