"""Disposable host-window acceptance. Run only on an idle test desktop."""

import subprocess as sp
import time

from desktop import Desktop

with Desktop() as d:
    for app, suffix, contents in [
        ("/System/Applications/TextEdit.app", "txt", "Glint · M3"),
        (
            "/System/Applications/Utilities/Terminal.app",
            "command",
            "#!/bin/sh\nprintf 'Glint M3\\n'\n",
        ),
        (
            "/Applications/Google Chrome.app",
            "html",
            "<title>M3</title><h1>Glint</h1>",
        ),
    ]:
        root = d.work / suffix
        root.mkdir()
        doc = root / ("check." + suffix)
        doc.write_text(contents)
        if suffix == "command":
            doc.chmod(0o700)
        runner = sp.Popen(["target/m3/focus", root, app, doc])
        try:
            for _ in range(160):
                if (root / "ready").exists() or runner.poll() is not None:
                    break
                time.sleep(0.1)
            assert (root / "ready").exists(), app
            d.send(260, 114, 21)
            assert any(r[3] == 370 for r in d.windows()), "detail not open"
            d.send(370, 221, 74)
            d.send(370, 331, 21)
            assert len(d.windows()) == 1
        finally:
            (root / "done").touch()
            code = runner.wait(timeout=6)
        assert code == 0, app
