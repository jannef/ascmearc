"""How far from the written key, and from the line's usual loudness, the performer holds its notes, and how quickly it goes from one to the next."""

import numpy as np

SURE = 0.55  # real held notes lie 0.085 semitones off the written key (standard deviation, 892 notes of the learned players), the performer's 0.155
MOST = 0.17  # and no held note further than twice that: outside the keys it has heard the performer strays further


def tuned(notes, key):
    """Each note as a whole brought nearer to its written key, `SURE` of its miss left; what moves inside the note stays. `notes`: on, off, key; `key` on the same clock."""
    t, at, miss = np.arange(len(key)), [], []
    for on, end, want in notes:
        held = key[(t >= on + 0.35 * (end - on)) & (t < max(on + 0.8 * (end - on), on + 0.35 * (end - on) + 2))]
        wide = min(2.0, 0.3 * (end - on))  # frames of 1/100 s or 1/50 s: soon there, soon gone
        at += [on + wide, end - wide]
        off = np.median(held) - want if len(held) else 0.0
        miss += [off - np.clip(SURE * off, -MOST, MOST)] * 2
    return key - np.interp(t, at, miss)


SPREAD, LOUDEST = 0.66, 9.7  # dB: real notes' levels lie within 11.0 (the middle nine tenths, 944 notes), the performer's with the score's marks on top within 16.6; the loudest real note


def levelled(notes, level, quiet=-29):
    """What to add to `level` (dB, 1/100 s) so that the notes' own levels spread as real ones do; what moves inside a note stays."""
    at, own = [], []
    for on, end, _ in notes:
        held = level[int(on) : int(end) + 1]
        held = held[held > quiet]
        if len(held) > 3:
            at.append((on + end) / 2)
            own.append(np.median(held))
    over = np.array(own) - np.median(own)
    return np.interp(np.arange(len(level)), at, np.clip(SPREAD * over, -LOUDEST, LOUDEST) - over)


QUICK = 0.5  # real players go from note to note (20 to 80 % of the way) in 12 to 14 ms, the performer in 25
LONGEST = 2.5  # hundredths of a second, however far the leap


def quick(notes, key):
    """The step from each note to one that touches it in `QUICK` of the time, about the moment the performer is half way. Over a short gap (they are of one breath) each note keeps its own
    pitch up to the gap's middle: what rings there is the old note and not a slide."""
    t, out = np.arange(len(key), dtype=float), key.copy()

    def rests(on, end, want):
        """The pitch the note itself comes to."""
        held = key[(t >= on + 0.35 * (end - on)) & (t < on + 0.8 * (end - on))]
        return np.median(held) if len(held) and abs(np.median(held) - want) < 0.5 else want

    for (a, b, k), (c, d, m) in zip(notes, notes[1:]):
        if c - b > 3:
            half = (b + c) / 2
            old, new = (t > b - 2) & (t <= half), (t > half) & (t < c + 1)
            out[old] = np.interp(b - 2, t, key) if abs(np.interp(b - 2, t, key) - k) < 0.5 else k
            late = min(c + 3, d)
            out[new] = np.interp(late, t, key) if abs(np.interp(late, t, key) - m) < 0.5 else m
            near = (t >= c + 1) & (t < c + (d - c) / 2) & (np.abs(key - m) > 0.5)  # still on its way in when it should have come
            out[near] = m
            continue
        if abs(m - k) < 1:
            continue
        k, m = rests(a, b, k), rests(c, d, m)
        begin, end = max(a, c - min(15, (b - a) / 2)), min(d, c + min(15, (d - c) / 2))
        fine = np.arange(begin, end, 0.1)
        way = (np.interp(fine, t, key) - k) / (m - k)
        there = np.flatnonzero((way[1:] >= 0.8) & (way[:-1] < 0.8))
        if not len(there):
            continue
        left = np.flatnonzero(way[: there[0] + 1] <= 0.2)
        first, last = fine[left[-1]] if len(left) else begin, fine[there[0]]
        half = (first + last) / 2
        wide = min(half - a, d - half)
        reach = min(0.8 * (last - first), 0.7 * wide)  # 0.8: a little past the slide's ends
        wide = min(2.5 * reach, wide)
        near = np.abs(t - half) < wide
        less = min(QUICK, LONGEST / (last - first)) if last > first else QUICK
        far = np.interp(np.abs(t[near] - half), [0, less * reach, wide], [0, reach, wide])
        out[near] = np.interp(half + np.sign(t[near] - half) * far, t, key)
    return out


SWING = 0.032  # half-tones: nine tenths of 829 held notes of the learned clarinettists swing less, quicker than a quarter second


def still(notes, key):
    """A held note's quick swing brought down to `SWING` where it is more; what goes slowly stays."""
    out = key.copy()
    for on, end, _ in notes:
        a, b = int(on) + 12, int(end) - 6
        if b - a < 25:
            continue
        v = key[a:b]
        fast = v - np.convolve(np.pad(v, 12, mode="edge"), np.ones(25) / 25, "valid")
        depth = 1.414 * fast[3:-3].std()
        if depth > SWING:
            edge = np.minimum(np.minimum(np.arange(b - a), np.arange(b - a)[::-1]) / 4, 1)
            out[a:b] -= (1 - SWING / depth) * edge * fast
    return out
