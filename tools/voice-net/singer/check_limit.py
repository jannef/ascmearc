"""Checks `limit.py` on a made-up singer: `python check_limit.py`."""

import numpy as np

from limit import LOUD, PEAK, course, limited, told

RATE = 48000
t = np.arange(60 * RATE) / RATE
song = 0.1 * np.sin(2 * np.pi * 440 * t) * 10 ** (np.sin(2 * np.pi * t / 5) * 8 / 20)  # 16 dB from soft to loud
for rests in (0.0, 0.5, 0.7, 0.95):
    for hush in (0, 1e-6):
        x = np.where(t < 60 * (1 - rests), song, hush * song)
        assert (limited(x, RATE) == x).all(), f"with {rests:.0%} of rests nothing is turned down"
        middle = course(x, RATE)[1]
        for up in (60, 113):
            y = x.copy()
            for at in (0.5, 1.3, 2.1):
                y[int(at * RATE) :][: RATE // 200] *= 10 ** (up / 20)
            loud, peak = told(limited(y, RATE), RATE)
            assert loud < LOUD + 1 and peak < PEAK + 1, "a leap is caught"
            assert abs(10 * np.log10(course(y, RATE)[1] / middle)) < 1, "and does not move the middle"
call = np.where(t < 0.5, song, 1e-6 * song)
assert (limited(call, RATE, [(0.0, 0.5, 69)]) == call).all(), "half a second in a minute is heard as singing where the notes are told"
print("limit: all checks hold")
