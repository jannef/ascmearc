"""How far a consonant is from the sung ones: 1 is as far as one sung take usually is from their middle.

Four things are heard: how long it is, its colour (13 bands at its middle, against the vowels), its course (the level over
its time), and how it lets go (the bands at the loudest of its second half). Each is the root of the mean square of what is off, in
sung takes' usual spread; the distance is their mean, and half as much again of the worst.
"""
import hashlib

import numpy as np

PARTS = {"length": slice(0, 1), "colour": slice(1, 15), "course": slice(15, 30), "release": slice(30, 44)}
# The least spread that counts: of a length in shares, of dB.
FLOOR = np.concatenate([[0.12], np.full(43, 2.0)])


EDGES = [60, 250, 500, 1000, 1500, 2000, 3000, 4000, 5000, 6300, 8000, 10000, 12500, 16000]
HUM = "b d ɡ z v ð m n ŋ l ɹ w j".split()  # the folds beat under these
HIGH = 60  # the lowest note a reference is taken from: a man's lower ones have partials where a soprano has none


def counts(p, key):
    """Which features say something: no band without a partial, and never the lowest."""
    f0 = 440 * 2 ** ((key - 69) / 12)
    ok = [a >= 250 and (p not in HUM or np.floor(b / f0) > np.floor(a / f0)) for a, b in zip(EDGES, EDGES[1:])] + [True]
    return np.array([True] + ok + [True] * 15 + ok)


def plain(x):
    """Lengths as logarithms; what lies under the room's floor as that floor."""
    x = np.array(x, float)
    x[..., 0] = np.log(np.maximum(x[..., 0], 5))
    x[..., 1:] = np.maximum(x[..., 1:], -50)
    return x


def kept_back(d):
    """The women's songs: three of the singers judge and never teach."""
    who = np.array([w.split("_")[0] for w in d["word"]])
    order = sorted(set(who), key=lambda w: hashlib.sha1(w.encode()).hexdigest())
    return np.isin(who, order[:3])


class Sung:
    """The middles and spreads of each consonant, `where`. The women's (`women`, a path) go before the man's where
    enough of them teach and enough are kept back to judge."""

    def __init__(self, path, where, held=False, women=None):
        self.rows, self.whose = {}, {}
        d = np.load(path)
        high = (d["where"] == where) & (d["key"] >= HIGH)
        for p in sorted(set(d["p"])):
            # He silences his voiced stops up here, as the women do not: no reference rather than that one.
            if not (women and p in ("b", "d", "ɡ")):
                self.add(p, d["x"][high & (d["p"] == p) & (d["held"] == held)], 8 if held else 12, "man")
        if women:
            d = np.load(women)
            back = kept_back(d)
            high = (d["where"] == where) & (d["key"] >= HIGH - 2)
            for p in sorted(set(d["p"])):
                pick = high & (d["p"] == p)
                if (pick & ~back).sum() >= 8 and (pick & back).sum() >= 3:
                    self.add(p, d["x"][pick & (back == held)], 1, "women")

    def add(self, p, x, least, whose):
        if len(x) >= least:
            x = plain(x)
            middle = np.median(x, 0)
            self.rows[p] = middle, np.maximum(1.483 * np.median(np.abs(x - middle), 0), FLOOR)
            self.whose[p] = f"{whose} {len(x)}"

    def parts(self, p, x, key):
        middle, spread = self.rows[p]
        # Past 4 usual spreads a miss counts straight, not by its square.
        off = np.abs(plain(x) - middle) / spread
        cost = np.where(off < 4, off**2, 8 * off - 16)
        ok = counts(p, key)
        return {k: float(np.sqrt(cost[s][ok[s]].mean())) for k, s in PARTS.items()}

    def far(self, p, x, key, length=True):
        each = [v for k, v in self.parts(p, x, key).items() if length or k != "length"]
        return np.mean(each) + 0.5 * max(each)
