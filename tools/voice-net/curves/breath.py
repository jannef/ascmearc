"""A breath as it is to be sung: true, and as loud as the score asks."""

import numpy as np

from judge import perform
from phrases import FLOOR, STEP

DRAWS = 16  # of which the truest is sung. Four are enough for most songs, not for three short notes in a leap (README.md)
BRIGHT = 0.85  # dB brighter for each dB louder: men's forte against piano, 185 phrases sung in both (women's 1.06)
STRAY = 0.5  # semitones a note's middle may lie off at no cost: one in five of real men's shortest notes does


def stray(notes, x):
    """How far a breath's notes lie off beyond STRAY, summed over them, semitones."""
    t = np.arange(len(x)) * STEP + (STEP - 1) / 2
    off = 0.0
    for on, end, key in notes:
        a, b = np.searchsorted(t, [on + 0.35 * (end - on), on + 0.8 * (end - on)])
        off += max(0.0, abs(float(np.median(x[a : max(b, a + 1), 0])) - key) - STRAY)
    return off


def at_loudness(notes, x, loud=0.0):
    """The breath with its middle loudness at `loud` dB, and as bright as singers are there. Its shape stays. Left to
    itself the performer sings a breath of a second 5 dB too softly: it had few such lessons, and no score told it."""
    t = np.arange(len(x)) * STEP + (STEP - 1) / 2
    sung = np.any([(t >= a) & (t < b) for a, b, _ in notes], 0)
    level, bright = np.median(x[sung, 1:], 0)
    x = x.copy()
    x[x[:, 1] > FLOOR + 1, 1] += loud - level
    x[:, 2] += BRIGHT * loud - bright
    return x


def breath(net, phrase, who, seed, loud=0.0, heat=1.0, draws=DRAWS):
    """One breath as it is to be sung: the truest of some draws, at the loudness asked for."""
    tries = perform(net, [phrase] * draws, seed, heat, "cpu", who)
    return at_loudness(phrase.notes, min(tries, key=lambda x: stray(phrase.notes, x)), loud)
