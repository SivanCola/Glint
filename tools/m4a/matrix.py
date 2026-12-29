"""Render fixed Rune HUD inputs and build an offline, filterable comparison index."""
import hashlib
import itertools
import json
import os
from pathlib import Path
import struct
import subprocess as sp

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/m4a/matrix"
PALETTES = ["glint", "graphite", "ocean", "sand", "iris", "contrast"]
BOTH = [0, 1]
MATERIALS = ["classic", "minimal"]


def render(name, material, layout, light, sample, scale):
    key = f"{layout}-{light}-{sample}-{scale}x.png"
    path = OUT / f"{name}-{material}-{key}"
    sp.run(
        ["target/release/examples/matrix", str(layout), str(light), sample,
         "--scale", str(scale), "--snap", path],
        env=dict(os.environ, GLINT_SNAP_PALETTE=name, GLINT_SNAP_MATERIAL=material),
        check=True, cwd=ROOT, stdout=sp.DEVNULL, timeout=15,
    )
    data = path.read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    w, h = struct.unpack(">II", data[16:24])
    ref = ROOT / "docs/m3/matrix" / key
    if ref.exists():
        assert ref.read_bytes()[16:24] == data[16:24], key
    return dict(name=name, material=material, layout=layout, light=light,
                sample=sample, scale=scale, src=path.name, w=w/scale, h=h/scale,
                baseline=f"../../../docs/m3/matrix/{key}" if ref.exists() else "",
                hash=hashlib.sha256(data).hexdigest())


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    sp.run(["cargo", "build", "--release", "--locked", "--offline", "-p", "glint-ui",
            "--features", "snapshots", "--example", "matrix"], check=True, cwd=ROOT)
    rows = []
    for case in itertools.product(MATERIALS, range(3), BOTH, ["normal", "mini"], [1, 2]):
        group = [render(p, *case) for p in PALETTES]
        assert len({r["hash"] for r in group}) == len(group), case
        rows.extend(group)
    assert len(rows) == 288
    for case in itertools.product(MATERIALS, range(3), BOTH,
                                  ["missing", "large", "mini-small", "mini-large"], [1, 2]):
        rows.append(render("glint", *case))
    sp.run(["swift", "tools/m4a/check.swift", *[OUT/r["src"] for r in rows]], cwd=ROOT, check=True)
    template = Path(__file__).with_name("index.html").read_text()
    (OUT / "index.html").write_text(template.replace("/*DATA*/", json.dumps(rows)))
    print(f"{len(rows)} snapshots verified: {OUT / 'index.html'}")


if __name__ == "__main__":
    main()
