"""Keep the versioned M3 reference dimensions and M4A pixel checks. Add fanless HUDs."""

import itertools
import subprocess as sp
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "m4a"))
import matrix

matrix.main()
files = []
for layout, light, scale in itertools.product(range(3), range(2), (1, 2)):
    image = matrix.render("glint", "classic", layout, light, "fanless", scale)
    files.append(matrix.OUT / image["src"])
    normal = matrix.OUT / f"glint-classic-{layout}-{light}-normal-{scale}x.png"
    assert normal.read_bytes() != files[-1].read_bytes()
sp.run(["swift", "tools/m4a/check.swift", *files], check=True)
print(len(files), "additional fanless snapshots verified")
