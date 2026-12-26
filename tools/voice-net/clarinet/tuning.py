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


def quick(notes, key):
    """The step from each note to one that touches it in `QUICK` of the time, about the moment the performer is half way."""
    t, out = np.arange(len(key), dtype=float), key.copy()
    for (a, b, k), (c, d, m) in zip(notes, notes[1:]):
        if c - b > 3 or abs(m - k) < 1:
            continue
        fine = np.arange(max(a, c - min(15, (b - a) / 2)), min(d, c + min(15, (d - c) / 2)), 0.1)
        way = (np.interp(fine, t, key) - k) / (m - k)
        there = np.flatnonzero((way[1:] >= 0.8) & (way[:-1] < 0.8))
        if not len(there):
            continue
        left = np.flatnonzero(way[: there[0] + 1] <= 0.2)
        if not len(left):
            continue
        first, last = fine[left[-1]], fine[there[0]]
        half, reach = (first + last) / 2, 0.8 * (last - first)  # 0.8: a little past the slide's ends
        wide = min(2.5 * reach, half - a, d - half)
        if wide <= reach:
            continue
        near = np.abs(t - half) < wide
        far = np.interp(np.abs(t[near] - half), [0, QUICK * reach, wide], [0, reach, wide])
        out[near] = np.interp(half + np.sign(t[near] - half) * far, t, key)
    return out
