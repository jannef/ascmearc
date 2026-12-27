"""What `sweep.py` found, against the real players and against what our pieces ask.

    hiss.py SWEEP.txt LESSONS.pt NAMES|all [CURVES.npz ...] [--band 1200 6000]

A place (key, loudness, brightness) fails where the noise lies less than 15 dB under the partials, unless the real players are as noisy there: then where it lies over 6 dB nearer than their worst tenth
on that key and its neighbours. CURVES: our lines as `group.py --curves` writes them, for how long our pieces stay on failing places.
"""

import argparse
import re
from pathlib import Path

import numpy as np
import torch

RATE, NEAREST, ALLOWED = 44100, 15.0, 6.0
from sweep import BRIGHT, LOUD, under  # noqa: E402  # isort: skip


def real(takes, names, band):
    """Of every held 0.4 s of the learned takes: key, and the noise's distance."""
    out = []
    for t in takes:
        if t["part"] != "train" or names != ["all"] and t["singer"] not in names:
            continue
        f, level, unlike = (t[k].numpy().astype(float) for k in ("f0", "level", "unlike"))
        y = t["sound"].numpy().astype(float) / 32767
        hop = len(y) / len(f)
        n = round(0.4 * RATE / hop)
        for i in range(0, len(f) - n, n // 2):
            s = slice(i, i + n)
            key = 69 + 12 * np.log2(np.maximum(f[s], 1) / 440)
            if (unlike[s] >= 0.5).any() or np.ptp(key) > 0.6 or level[s].min() < level.max() - 35:
                continue
            middle = float(np.median(key))
            out.append((middle, under(y[int(i * hop) : int((i + n) * hop)], 440 * 2 ** ((middle - 69) / 12), *band)))
    return np.array(out)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("sweep", type=Path)
    ask.add_argument("lessons")
    ask.add_argument("names")
    ask.add_argument("curves", nargs="*")
    ask.add_argument("--band", type=float, nargs=2, default=(1200, 6000))
    ask = ask.parse_args()
    got = {}
    for v, loud, key, row in re.findall(r"vowel (\d) loud ([+-]\d+) key (\d+) +(.*)", ask.sweep.read_text()):
        got[int(v), int(key), int(loud)] = [float(x) for x in row.split()]
    player = real(torch.load(f"{ask.lessons}.0", map_location="cpu"), ask.names.split(","), ask.band)
    keys, bar, missed = sorted({k for _, k, _ in got}), {}, 0
    for k in keys:
        near = player[abs(player[:, 0] - k) <= 1.5, 1]
        tenth = np.quantile(near, 0.1) if len(near) >= 8 else np.nan
        bar[k] = NEAREST if np.isnan(tenth) else min(NEAREST, tenth - ALLOWED)
        worst = {v: min(min(row) for (w, key, _), row in got.items() if (w, key) == (v, k)) for v in sorted({v for v, _, _ in got})}
        bad = [v for v in worst if worst[v] < bar[k]]
        missed += bool(bad)
        if bad or min(worst.values()) < NEAREST:
            print(f"  key {k}: worst by vowel {({v: round(x) for v, x in worst.items()})}; players' worst tenth {tenth:.0f}, {len(near)} times; bar {bar[k]:.0f}{'  MISS' if bad else ''}")
    lowest = min(min(row) for row in got.values())
    print(f"{ask.sweep.stem}: {missed} of {len(keys)} keys miss; the nearest anywhere {lowest:.0f} dB")
    held = failing = 0.0
    for f in ask.curves:
        z = np.load(f)
        for on, end, key in z["notes"]:
            x, k = z["x"][int(on) : int(end)].astype(float), round(float(key))
            held += end - on
            if (0, k, LOUD[0]) not in got or end - on < 8:
                continue
            loud, bright = np.median(x[:, 1]), np.median(x[:, 2])
            failing += (end - on) * (np.interp(loud, LOUD, [np.interp(bright, BRIGHT, got[0, k, d]) for d in LOUD]) < bar[k])
    if held:
        print(f"  our pieces ask that for {failing / 100:.1f} s of {held / 100:.0f}")


if __name__ == "__main__":
    main()
