"""How far from the written key, and from the line's usual loudness, the performer holds its notes."""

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
