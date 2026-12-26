"""Pieces of voice that stand alone: a sound too short to be a syllable, with a hole on either side.

    python stutter.py FILE.wav...

An island is 20 to 80 ms long, within 15 dB of the loudness around it (the middle of what sounds within a second), and lies
between two holes, each 20 dB or more under the island's top and 20 to 200 ms long, with voice again beyond them. A sung word
has such places where a weak vowel is squeezed between two stops; more than a real singer has is heard as a stutter.
"""
import sys

import numpy as np

STEP, LONG, HOLE, DEEP, NEAR = 0.005, (0.02, 0.08), (0.02, 0.2), 20.0, 15.0


def islands(x, rate):
    """`[(when, how long, the hole before, the hole after, how deep)]`, seconds and dB."""
    n = int(STEP * rate)
    wide = np.convolve(np.asarray(x, float) ** 2, np.hanning(2 * n + 1) / n, "same")[::n]
    level = 10 * np.log10(wide[: len(x) // n] + 1e-12)
    out, k = [], 0
    reach = int(1 / STEP)
    for top in range(1, len(level) - 1):
        if not level[top - 1] < level[top] >= level[top + 1]:
            continue
        near = level[max(top - reach, 0) : top + reach]
        sounds = near[near > near.max() - 25]
        if level[top] < np.median(sounds) - NEAR:
            continue
        under = level < level[top] - DEEP
        most = int(LONG[1] / STEP) + 1
        left = next((top - i for i in range(1, most + 1) if top >= i and under[top - i]), None)
        right = next((top + i for i in range(1, most + 1) if top + i < len(level) and under[top + i]), None)
        if left is None or right is None or not LONG[0] <= (right - left - 1) * STEP <= LONG[1]:
            continue
        back = level > level[top] - NEAR
        before = next((i for i in range(1, int(HOLE[1] / STEP) + 1) if left - i >= 0 and back[left - i]), None)
        after = next((i for i in range(1, int(HOLE[1] / STEP) + 1) if right + i < len(level) and back[right + i]), None)
        if before is None or after is None or min(before, after) * STEP < HOLE[0] or level[left + 1 : right].max() > level[top]:
            continue
        deep = level[top] - max(level[left - before : left + 1].min(), level[right : right + after + 1].min())
        out.append((left * STEP, (right - left - 1) * STEP, before * STEP, after * STEP, deep))
    return out


if __name__ == "__main__":
    import soundfile

    for name in sys.argv[1:]:
        x, rate = soundfile.read(name)
        found = islands(x if x.ndim == 1 else x.mean(1), rate)
        print(f"{name}: {len(found)} in {len(x) / rate:.0f} s", *(f"\n  {a:6.2f} s, {1000 * b:.0f} ms, holes {1000 * c:.0f} and {1000 * d:.0f} ms, {e:.0f} dB deep" for a, b, c, d, e in found))
