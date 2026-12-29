"""Isolated Glint diagnostic instance. Never read or change a user's settings."""

import os
import plistlib
import subprocess as sp
import time
from pathlib import Path

BIN = Path("target/m4c")
FIELDS = [
    "ns",
    "draws",
    "samples",
    "reads",
    "failures",
    "recovered",
    "suspended",
    "ports",
    "cf",
    "io",
    "smc",
    "watch",
    "mask",
    "history",
    "longest",
    "visible",
    "cpu",
    "net",
    "frozen",
    "all",
]


class Session:
    def __init__(
        self,
        path,
        *,
        passthrough=True,
        level=0,
        raw=False,
        mirror=False,
        passive_detail=False,
        material="classic",
        command=None,
    ):
        self.path = path
        path.mkdir(parents=True, exist_ok=False)
        prefs = (
            f"4 62 77 true true {str(passthrough).lower()} false 94 255 false 0 0 1 7 0,1,2,4,5,6,7 "
            f"1 0 {level} true false {str(mirror).lower()} 0 0 - - 0 0 0 palette=glint material={material} glass=regular"
        )
        (path / "settings").write_text(prefs)
        self.log = path / "probe.log"
        env = dict(
            os.environ, GLINT_TEST_HOME=str(path.resolve()), M3_PASSIVE_PREFS="1"
        )
        for k in (
            "GLINT_TRACE",
            "RUNE_MONITOR_TRACE",
            "GLINT_M4C_RAW",
            "RUNE_SYSTEM_MATERIAL",
        ):
            env.pop(k, None)
        # Direct diagnostic exec does not inherit Launch Services options.
        settings = plistlib.loads(Path("packaging/Info.plist").read_bytes())
        for key, value in settings["LSEnvironment"].items():
            env.setdefault(key, value)
        if passive_detail:
            env["GLINT_PASSIVE_DETAIL"] = "1"
        if raw:
            env["GLINT_M4C_RAW"] = "1"
        self.start = time.monotonic()
        with self.log.open("w") as f:
            self.proc = sp.Popen(
                command or [BIN / "probe"],
                env=env,
                stdin=sp.PIPE,
                stdout=f,
                stderr=f,
                text=True,
            )
        self.output = self.log.open()

    def send(self, w, x=0, y=0):
        print(w, x, y, file=self.proc.stdin, flush=True)

    def event(self, code, detail=0):
        self.send(-1, code, detail)

    def fixture(self, code):
        self.event(26, code)

    def read(self, tag, timeout=8):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            line = self.output.readline()
            if line.startswith(tag + " "):
                return line.split()[1:]
            if self.proc.poll() is not None:
                break
            if not line:
                time.sleep(0.012)
        raise RuntimeError(f"{tag} timeout in {self.log}: {self.proc.poll()}")

    def state(self):
        self.fixture(0)
        fields = self.read("STATE")
        assert len(fields) == len(FIELDS), fields
        s = dict(zip(FIELDS, map(int, fields)))
        assert 0 < s["ports"] and s["history"] <= 64 and s["longest"] <= 128, s
        return s

    def windows(self):
        rows = sp.check_output([BIN / "list", str(self.proc.pid)], text=True, timeout=6)
        return [list(map(int, row.split())) for row in rows.splitlines()]

    def __enter__(self):
        try:
            self.read("READY")
            return self
        except BaseException:
            self.proc.kill()
            self.proc.wait()
            self.proc.stdin.close()
            self.output.close()
            raise

    def __exit__(self, exc, *args):
        try:
            if self.proc.poll() is None:
                self.event(8)
                self.proc.wait(timeout=8)
            if exc is None and self.proc.returncode:
                raise RuntimeError(f"Glint exit {self.proc.returncode}")
        finally:
            if self.proc.poll() is None:
                self.proc.kill()
                self.proc.wait()
            self.proc.stdin.close()
            self.output.close()


def usage(pid):
    import ctypes as c

    if not hasattr(usage, "lib"):
        usage.lib = c.CDLL(str((BIN / "usage.dylib").resolve()))
        usage.lib.usage_sample.argtypes = [c.c_int, c.POINTER(c.c_double)]
        usage.lib.usage_sample.restype = c.c_int
    buf = (c.c_double * 8)()
    if usage.lib.usage_sample(pid, buf):
        raise RuntimeError(f"proc_pidinfo failed: {pid}")
    return dict(
        zip(
            ["cpu_s", "footprint", "rss", "irq", "idle", "energy_nj", "threads", "fds"],
            buf,
        )
    )
