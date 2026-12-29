"""OS-enforced restrictions on child processes only. No machine setting changes."""

import errno
import subprocess as sp
import sys

from session import BIN, Session

profile = '(version 1)(allow default)(deny network-outbound (remote ip "*:*"))'
sandbox = ["/usr/bin/sandbox-exec", "-p", profile]
assert int(
    sp.check_output(
        [
            *sandbox,
            sys.executable,
            "-c",
            'import socket; print(socket.socket().connect_ex(("127.0.0.1",9)))',
        ]
    )
) in (errno.EPERM, errno.EACCES)
with Session(BIN / "offline", raw=True, command=[*sandbox, BIN / "probe"]) as app:
    app.fixture(7)
    app.fixture(2)
    app.fixture(5)
    app.read("DATA")
    off = app.read("DATA")
    assert float(off[1]) >= 0 and min(map(float, off[3:5])) == -1
    assert len(app.windows()) == 1
    app.fixture(6)
    assert float(app.read("DATA")[3]) == -1
    assert min(map(float, app.read("DATA")[3:5])) >= 0
    assert app.state()["mask"] == 255
    print("PASS blocked IP, unavailable interface, warm-up, counters recovered")
sp.run(
    [
        "cargo",
        "build",
        "--release",
        "--offline",
        "--locked",
        "-p",
        "glint-macos",
        "--example",
        "audit",
    ],
    check=True,
)
for name, command in [
    ("normal", []),
    ("denied", ["sandbox-exec", "-p", "(version 1)(allow default)(deny iokit-open)"]),
]:
    log = sp.check_output(
        [*command, "target/release/examples/audit"], text=True, timeout=60
    )
    (BIN / (name + ".log")).write_text(log)
    assert log.count("closed [0, 0, 0, 0]") == 50
    if name == "denied":
        assert "Err(Denied)" in log and "Ok(Disk" in log
    print("PASS", name, "50 cycles")
