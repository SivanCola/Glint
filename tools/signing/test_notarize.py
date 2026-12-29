from __future__ import annotations

import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import stat
import tempfile
import unittest
from unittest import mock


SCRIPT = Path(__file__).resolve().parents[1] / "notarize-macos"
LOADER = importlib.machinery.SourceFileLoader("glint_notarize", str(SCRIPT))
SPEC = importlib.util.spec_from_loader(LOADER.name, LOADER)
assert SPEC
NOTARIZE = importlib.util.module_from_spec(SPEC)
LOADER.exec_module(NOTARIZE)


class AuthenticationTests(unittest.TestCase):
    def test_profile_keeps_credentials_out_of_arguments(self) -> None:
        self.assertEqual(
            NOTARIZE.authentication({"GLINT_NOTARY_PROFILE": "glint-notary"}),
            ["--keychain-profile", "glint-notary"],
        )

    def test_missing_api_credentials_fail_closed(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "APPLE_API_KEY_PATH"):
            NOTARIZE.authentication({})


class NotarizationTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory(prefix="glint-notarize-test-")
        self.root = Path(self.temporary.name)
        self.app = self.root / "Glint.app"
        self.app.mkdir()
        self.diagnostics = self.root / "diagnostics"
        self.calls = self.root / "calls.txt"
        self.bin = self.root / "bin"
        self.bin.mkdir()
        fake = self.bin / "fake-command"
        fake.write_text(
            """#!/usr/bin/env python3
import json
import os
from pathlib import Path
import sys

name = Path(sys.argv[0]).name
args = sys.argv[1:]
with Path(os.environ["FAKE_CALLS"]).open("a") as output:
    output.write(json.dumps([name, *args]) + "\\n")
if name == "xcrun":
    operation = args[:2]
    if operation == ["notarytool", "submit"]:
        status = os.environ["FAKE_NOTARY_STATUS"]
        submission = "00000000-0000-4000-8000-000000000001"
        print(json.dumps({"id": submission, "status": status}))
    elif operation == ["notarytool", "log"]:
        print(json.dumps({"issues": []}))
    elif args[0] == "stapler":
        print("The staple and validate action worked!")
    else:
        raise SystemExit(2)
else:
    print("ok")
"""
        )
        fake.chmod(fake.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        for name in ("codesign", "ditto", "spctl", "xcrun"):
            (self.bin / name).symlink_to(fake)
        self.environment = {
            "PATH": f"{self.bin}:{os.environ['PATH']}",
            "FAKE_CALLS": str(self.calls),
            "GLINT_SIGN_IDENTITY": "Developer ID Application: Glint Test (TEAMID)",
            "APPLE_API_KEY_PATH": str(self.root / "notary.p8"),
            "APPLE_API_KEY_ID": "KEYID",
            "APPLE_API_ISSUER_ID": "ISSUER",
        }

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def test_accepted_submission_is_stapled_and_saved_without_credentials(self) -> None:
        self.environment["FAKE_NOTARY_STATUS"] = "Accepted"
        with mock.patch.dict(os.environ, self.environment, clear=False):
            NOTARIZE.notarize(self.app, self.diagnostics, self.environment)

        submission = json.loads((self.diagnostics / "submission.json").read_text())
        self.assertEqual(
            submission,
            {
                "id": "00000000-0000-4000-8000-000000000001",
                "status": "Accepted",
                "exit_code": 0,
            },
        )
        self.assertEqual(json.loads((self.diagnostics / "notary-log.json").read_text()), {"issues": []})
        text = (self.diagnostics / "submission.json").read_text()
        self.assertNotIn("APPLE_API_KEY_PATH", text)
        self.assertNotIn("notary.p8", text)
        calls = [json.loads(line) for line in self.calls.read_text().splitlines()]
        self.assertIn(["xcrun", "stapler", "staple", str(self.app)], calls)
        self.assertIn(["xcrun", "stapler", "validate", str(self.app)], calls)
        self.assertIn(["spctl", "--assess", "--verbose=4", "--type", "exec", str(self.app)], calls)

    def test_rejected_submission_fails_even_when_notarytool_exits_zero(self) -> None:
        self.environment["FAKE_NOTARY_STATUS"] = "Invalid"
        with (
            mock.patch.dict(os.environ, self.environment, clear=False),
            self.assertRaisesRegex(RuntimeError, "Notarization did not succeed"),
        ):
            NOTARIZE.notarize(self.app, self.diagnostics, self.environment)
        self.assertEqual(
            json.loads((self.diagnostics / "submission.json").read_text())["status"],
            "Invalid",
        )
        calls = [json.loads(line) for line in self.calls.read_text().splitlines()]
        self.assertNotIn(["xcrun", "stapler", "staple", str(self.app)], calls)


if __name__ == "__main__":
    unittest.main()
