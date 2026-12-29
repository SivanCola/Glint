"""Sequential HUD smoke test. WindowServer and GPU readings are whole-machine context."""

import json
import os
import re
import statistics
import subprocess as sp
import tempfile
import time
from pathlib import Path

out = Path("target/m4b")
out.mkdir(parents=True, exist_ok=True)
sp.run(
    ["clang", "-Wall", "-Werror", "tools/m4b/resource.c", "-o", out / "resource"],
    check=True,
)
exe = Path("dist/M4B/Glint.app/Contents/MacOS/Glint")
ws = sp.check_output(["pgrep", "-x", "WindowServer"], text=True).splitlines()[0]


def counters(pid):
    t = sp.check_output(["ps", "-p", ws, "-o", "time="], text=True).strip()
    total = 0
    for part in t.split(":"):
        total = total * 60 + float(part)
    gpu = re.search(
        r'"Device Utilization %"=(\d+)',
        sp.check_output(["ioreg", "-r", "-c", "IOAccelerator", "-d", "1"], text=True),
    )
    data = sp.check_output([out / "resource", str(pid)], text=True)
    return [
        time.monotonic(),
        *map(float, data.split()),
        total,
        int(gpu[1]) if gpu else None,
    ]


def sample(material, style):
    with tempfile.TemporaryDirectory(prefix="glint-bench.", dir="/tmp") as temp:
        text = (
            "4 1130 120 false true false false 94 255 false 0 0 1 7 0,1,2,4,5,6,7 "
            f"1 0 2 true true false 0 0 - - 0 0 0 palette=ocean material={material} glass={style}"
        )
        (Path(temp) / "settings").write_text(text)
        env = dict(os.environ, GLINT_TEST_HOME=temp)
        p = sp.Popen([exe], env=env)
        try:
            time.sleep(5)
            samples = [counters(p.pid)]
            for i in range(1, 13):
                time.sleep(max(0, samples[0][0] + i - time.monotonic()))
                samples.append(counters(p.pid))
            assert p.poll() is None
            a, b = samples[0], samples[-1]
            elapsed = b[0] - a[0]
            gpu = [s[6] for s in samples if s[6] is not None]
            report = {
                "material": material,
                "style": style,
                "seconds": round(elapsed, 2),
                "cpu_percent": round((b[1] - a[1]) * 100 / elapsed, 3),
                "peak_footprint_mb": round(max(s[2] for s in samples) / 1e6, 2),
                "cpu_energy_mj": round((b[3] - a[3]) / 1e6, 3) if b[3] else None,
                "wakes_per_s": round((b[4] - a[4]) / elapsed, 2),
                "windowserver_cpu": round((b[5] - a[5]) * 100 / elapsed, 2),
                "gpu_percent": round(statistics.mean(gpu), 2) if gpu else None,
            }
            print(report, flush=True)
            return {"summary": report, "samples": samples}
        finally:
            p.terminate()
            p.wait(timeout=5)


results = [
    sample(*case)
    for case in [
        ("classic", "regular"),
        ("frosted", "regular"),
        ("glass", "regular"),
        ("glass", "clear"),
    ]
]
(out / "profile.json").write_text(json.dumps(results, indent=2))
