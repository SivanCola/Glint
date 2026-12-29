"""Deterministic acceptance checks for timing, missing values and counter wraps."""

import tempfile
import unittest
from pathlib import Path

from analyze import analyze, pct_gap


class Accuracy(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.folder = Path(directory.name)
        (self.folder / "app").mkdir()
        (self.folder / "complete").touch()
        self.log = self.folder / "app/probe.log"
        self.ref = self.folder / "reference.csv"
        rows = []
        for sec in range(61):
            ns = sec * 10**9
            rows.extend(
                [
                    f"PAGES {ns} 100 1 10 20 30",
                    f"DATA {ns} 25 60 1000 500 60 100 10 20 30 1",
                ]
            )
            if not sec:
                continue
            rows.extend([f"GPU {ns} 20", f"EXTRA {ns} Gpu Ok(Gpu {{ percent: 20 }})"])
            if sec % 3 == 0:
                rows.extend(
                    [
                        f"SMC {ns} Tp05 42.5",
                        f"SMC {ns} FNum 1",
                        f"SMC {ns} F0Ac 1000",
                        f"EXTRA {ns} Temperature Ok(Temperature {{ mean: 42.5, max: 42.5, count: 1 }})",
                        f"EXTRA {ns} Fan Ok(Fan(Fans {{ count: 1, rpm: [Some(1000)] }}))",
                    ]
                )
            if sec % 30 == 0:
                rows.append(f"EXTRA {ns} Disk Ok(Disk {{ total: 100, available: 50 }})")
        self.log.write_text("\n".join(rows))
        self.ref.write_text(
            "".join(
                f"{i * 10**8},{i},0,{3 * i},0,{(100 * i - 200) % 2**32},{i * 50},1,1,100,50\n"
                for i in range(601)
            )
        )

    def test_wrap_and_zero(self):
        row = analyze(self.folder)
        self.assertEqual(row["issues"], [])
        self.assertEqual(row["down"], 60000)
        self.assertEqual(pct_gap(0, 0), 0)
        self.assertIsNone(pct_gap(100, 0))

    def test_bad_sample(self):
        self.log.write_text(
            self.log.read_text()
            .replace("25 60", "30 62")
            .replace("Gpu Ok", "Gpu Err", 1)
        )
        row = analyze(self.folder)
        self.assertIn("missing", row["issues"])
        self.assertIn("memory_pp", row["issues"])
        self.assertIn("cpu", row["issues"])

    def test_worker_end_boundary(self):
        src = self.log.read_text()
        for lag, missing in [(479000, 0), (101000000, 1)]:
            self.log.write_text(
                src.replace("EXTRA 60000000000 Gpu", f"EXTRA {60000000000 + lag} Gpu")
            )
            self.assertEqual(analyze(self.folder)["missing"]["Gpu"], missing)

    def test_discontinuity(self):
        self.ref.write_text("\n".join(self.ref.read_text().splitlines()[10:]))
        with self.assertRaises(AssertionError):
            analyze(self.folder)
