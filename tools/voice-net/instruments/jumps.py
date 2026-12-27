"""Jumps within held notes, a minute: over 100 cents or over 6 dB within 30 ms, the vibrato's own turn and a note's ends left out.

    jumps.py SHARED PART RUN...     (or ID,ID,... in PART's place) with the performer's own curves beside the real ones (4 draws)
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import teach  # noqa: E402, F401
import moves  # noqa: E402


def count(notes, x):
    """(jumps of pitch, jumps of loudness, seconds listened to) of a breath's curves, 100 a second."""
    out = np.zeros(3)
    for on, off, _ in notes:
        a, b = int(on) + 15, int(min(off, len(x))) - 8
        if b - a < 25:
            continue
        out[2] += (b - a) / 100
        for k, most in ((0, 1.0), (1, 6.0)):
            y = x[a:b, k]
            step = np.abs(y[3:] - y[:-3])
            # A vibrato that swings wider than the bound by itself: judged from its own usual step on.
            over = step > most + (3 * np.median(step) if k == 0 else 0)
            out[k] += np.count_nonzero(np.diff(np.concatenate([[0], over.astype(int)])) == 1)
    return out


if __name__ == "__main__":
    from judge import frames, open_net, perform
    from phrases import load

    parts = {"train", "val", "test"}
    held = load(sys.argv[1], {sys.argv[2]}) if sys.argv[2] in parts else [p for p in load(sys.argv[1], parts) if p.id.split("#")[0] in sys.argv[2].split(",")]
    show = lambda name, each: print(f"{name:24}" + "  ".join(f"{v:6.2f}" for v in 60 * sum(each)[:2] / sum(each)[2]) + f"   pitch, loudness a minute, {sum(each)[2]:.0f} s")
    show("real", [count(p.notes, frames(p.curves)) for p in held])
    for run in sys.argv[3:]:
        net = open_net(run, held[0].score.shape[1], "cpu")
        show(Path(run).name, [count(p.notes, frames(x)) for seed in range(4) for p, x in zip(held, perform(net, held, 1000 * seed + 1, 1.0, "cpu"))])
