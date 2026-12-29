"""Application-only input, temporary configurations, synthetic workspace events."""

import time

from desktop import Desktop


def one(d, w, h=None):
    frames = [r for r in d.windows() if r[3] == w and (h is None or r[4] == h)]
    assert len(frames) == 1, (w, h, d.windows(), d.log.read_text()[-300:])
    return frames[0]


def policy(d):
    d.send(-6, 0, 0)
    return [s for s in d.log.read_text().splitlines() if s.startswith("POLICY")][-1]


def prefs(d, tab):
    d.event(7)
    d.send(500, 65 + 91 * tab, 75)
    one(d, 500)


def drag_metric(d, start, end):
    d.send(-8, 60, start)
    d.send(-9, 60, end)
    d.send(-10, 60, end)


def save(d):
    d.send(500, 438, 539)


def cancel(d):
    d.send(500, 348, 539)


def key(d, slot, code):
    d.send(500, 301, 331 + slot * 47)
    d.send(-4, code, 786432)


with Desktop() as d:
    print(d.work, flush=True)
    time.sleep(0.5)
    orig = one(d, 260, 58)
    initial = d.settings.read_text()
    assert initial.startswith("4 ")
    prefs(d, 0)
    d.send(500, 315, 198)
    one(d, 461, 37)
    d.send(500, 400, 241)
    one(d, 371, 29)
    d.send(500, 431, 199)
    one(d, 142, 98)
    d.send(500, 317, 282)
    d.send(500, 427, 325)
    d.send(500, 343, 410)
    d.send(500, 152, 76)
    d.send(500, 454, 317)
    drag_metric(d, 319, 275)
    d.send(500, 250, 73)
    d.send(500, 315, 167)
    d.send(500, 315, 216)
    cancel(d)
    assert one(d, 260) == orig and d.settings.read_text() == initial
    print("PASS live resize/theme/order/interval/interface and cancel", flush=True)
    prefs(d, 0)
    d.send(500, 400, 241)
    d.send(500, 428, 199)
    d.send(500, 317, 282)
    d.send(500, 152, 76)
    d.send(500, 454, 317)
    drag_metric(d, 319, 275)
    drag_metric(d, 363, 187)  # Hidden temperature cannot join the visible rows.
    d.send(500, 247, 73)
    d.send(500, 427, 165)
    save(d)
    one(d, 142, 127)
    start = len(d.trace.read_text().splitlines())
    time.sleep(5.3)
    rows = d.trace.read_text().splitlines()
    assert len(rows) in (start + 1, start + 2)
    assert float(rows[-1].split(",")[1]) >= 0
    d.send(142, 51, 73)
    one(d, 370)
    d.event(3)
    saved = d.settings.read_text()
    assert "2 1 1 23 0,1,4,2,5,6,7 5 " in saved, saved
    print("PASS five-second baseline, resident GPU, vertical Mini, reordered selection")
with Desktop(saved) as d:
    time.sleep(0.4)
    one(d, 142, 127)
    prefs(d, 0)
    d.send(500, 70, 539)
    save(d)
    one(d, 260)
    prefs(d, 3)
    for x, level in [(213, "level=-"), (320, "level=0 "), (427, "level=3 ")]:
        d.send(500, x, 209)
        actual = policy(d)
        print(actual)
        assert level in actual
    for _ in range(10):
        d.send(500, 453, 379, wait=0.17)
        assert "full=0" in policy(d)
        d.send(500, 452, 379, wait=0.17)
        assert "full=1" in policy(d)
    cancel(d)
    for _ in range(10):
        d.event(21, wait=0.14)
        d.event(10, 3, wait=0.15)
        assert not d.windows()
        d.event(10, 0, wait=0.14)
        d.event(11, 3, wait=0.14)
        assert not d.windows()
        d.event(11, 0, wait=0.17)
        one(d, 260)
    print(
        "PASS restart/defaults, levels and 10 full-screen policy/space/lock/sleep fixture cycles"
    )
    d.send(-2, 2, 0)
    d.send(-5, 113, 131)
    prefs(d, 3)
    d.send(500, 449, 263)
    save(d)
    d.send(-5, 1114, 150)
    for _ in range(10):
        d.send(-2, 1, 0)
        assert one(d, 260)[1] < 864
        d.send(-2, 2, 0)
        frames = d.windows()
        assert len(frames) == 2 and sorted(r[1] for r in frames) == [592, 1114], frames
    print("PASS 10 test display disconnections and returns, two native windows")
    prefs(d, 3)
    d.send(500, 449, 263)
    save(d)
    d.send(-2, 0, 0)
    prefs(d, 4)
    d.send(500, 452, 271)
    save(d)
    assert "login=1" in policy(d)
    prefs(d, 4)
    d.send(500, 452, 271)
    save(d)
    assert "login=0" in policy(d)
    d.send(-3, 3, 0)
    prefs(d, 4)
    d.send(500, 452, 271)
    save(d)
    one(d, 500)
    cancel(d)
    d.send(-3, 0, 0)
    print("PASS simulated login approval, revocation and denial")
    prefs(d, 4)
    key(d, 0, 46)
    key(d, 1, 4)
    key(d, 2, 35)
    save(d)
    assert d.settings.read_text().splitlines()[0].split()[25:28] == ["6190", "6148", "6179"]
    with Desktop() as second:
        prefs(second, 4)
        key(second, 0, 46)
        save(second)
        one(second, 500)
        key(second, 0, 45)
        save(second)
        assert second.settings.read_text().splitlines()[0].split()[25:28] == ["6189", "0", "0"]
    d.event(23)
    assert "pass=1" in policy(d)
    d.event(22)
    assert not d.windows()
    d.reopen()
    one(d, 260)
    one(d, 500)
    assert "pass=0" in policy(d)
    print("PASS Carbon conflict, rebind, pass-through, hide, same-instance recovery")
