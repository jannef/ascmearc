"""A performer's steps of 20 ms as values 10 ms apart. A step is the mean of two of them. Drawn straight from mean to mean, a leap from note to note
takes twice its time, whoever plays; the mean itself says between which two values the pitch leapt, and there the leap goes back (README.md, "The steps").

`LEAPS=1`; without it straight everywhere, as every performer was drawn until 27.12.
"""

import os

import numpy as np

LEAPS = os.environ.get("LEAPS") == "1"
LEAP = 0.7  # half-tones from the step before to the step after, one way: what no vibrato does in 40 ms


def frames(x):
    """x: a row a step, the pitch first."""
    t = np.arange(2 * len(x)) / 2 - 0.25
    out = np.stack([np.interp(t, np.arange(len(x)), c) for c in x.T], 1)
    if not LEAPS:
        return out
    key = x[:, 0]
    around = np.pad(key, 1, mode="edge")
    before, after = around[:-2], around[2:]
    leaps = (np.abs(after - before) >= LEAP) & ((key - before) * (after - key) > 0)
    # How far a step's two values part from its mean: till one is the step before's or after's own. Two leaping steps side by side share the way between them, so that the pitch never turns back.
    part = np.pad(np.where(leaps, np.minimum(np.abs(key - before), np.abs(after - key)), 0.0), 1)
    way = np.pad(np.abs(np.diff(key)), 1)
    share = np.minimum(1.0, way / np.maximum(part[:-1] + part[1:], 1e-9))
    part = part[1:-1] * np.minimum(share[:-1], share[1:]) * np.sign(after - before)
    for j in np.flatnonzero(leaps):
        out[2 * j : 2 * j + 2, 0] = key[j] - part[j], key[j] + part[j]
        if not leaps[j - 1]:
            out[2 * j - 1, 0] = before[j]
        if not leaps[j + 1]:
            out[2 * j + 2, 0] = after[j]
    return out
