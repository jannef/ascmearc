"""Singers who sing together: a narrower vibrato, and nobody at exactly the same moment as another. Both are computed
ahead, from the score and the performer's breath. Nobody is pulled towards the chord: real singers are not (README.md)."""

import copy
import tomllib
from pathlib import Path

import numpy as np

RULES = tomllib.loads((Path(__file__).parent / "together.toml").read_text())
SHARED = 0.15  # seconds: two singers' moments as near as this are one moment
BELL = 19  # steps of the curves: 0.38 s, two turns of a vibrato, so that the slow course has none of it


def with_others(note, others):
    """Whether at least half of a note, `(on, off, ...)`, is sung with somebody of `others`."""
    t = np.linspace(*note[:2], 41)[:-1]
    return bool(len(others)) and np.mean(np.any([(t >= a) & (t < b) for a, b, *_ in others], 0)) >= 0.5


def moved(breaths, others, chance):
    """One singer's breaths, lists of `(on, off, key, ...)` in seconds, with each moment shared with a note of `others`
    drawn from the spread. It is done to the score, so that the words go with their notes."""
    moments = np.array([m for note in others for m in note[:2]])

    def draw(kind, at, room):
        far = np.clip(chance.normal(), -2, 2) * RULES["spread"][kind]
        shared = len(moments) and abs(moments - at).min() < SHARED
        return at + float(np.clip(far, -room, room)) if shared else at

    out = []
    for breath in breaths:
        notes = [list(n) for n in breath]
        room = [(off - on) / 4 for on, off, *_ in breath]
        notes[0][0] = draw("entry", breath[0][0], room[0])
        for i in range(1, len(notes)):
            # Tied to the note before: they part at one moment.
            notes[i][0] = notes[i - 1][1] = draw("change", breath[i][0], min(room[i - 1 : i + 1]))
        notes[-1][1] = draw("release", breath[-1][1], room[-1])
        out.append(copy.copy(breath))  # a breath may carry marks of its own
        out[-1][:] = [tuple(n) for n in notes]
    return out


def narrowed(x, notes, shares):
    """The performer's breath, [steps, (key, level, bright)], with the ripple about its slow course cut to each note's
    share. `notes`: `(on, off, ...)` in steps. How a note begins and how it is left stay as they are."""
    out, half = x.copy(), BELL // 2
    bell = np.hanning(BELL + 2)[1:-1]
    bell /= bell.sum()
    for (on, off, *_), share in zip(notes, shares):
        a, b = max(int(np.ceil(on)) + 3, 0), min(int(off) - 1, len(x))
        if share == 1 or b - a < BELL:
            continue
        y = x[a:b]
        wide = np.concatenate([2 * y[0] - y[half:0:-1], y, 2 * y[-1] - y[-2 : -half - 2 : -1]])
        slow = np.stack([np.convolve(c, bell, "valid") for c in wide.T], 1)
        t = np.arange(b - a)
        w = np.clip(np.minimum(t / 6, (b - a - 1 - t) / 5), 0, 1)[:, None]
        out[a:b] -= (1 - share) * w * w * (3 - 2 * w) * (y - slow)
    return out
