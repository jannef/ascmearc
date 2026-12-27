"""What the score says of each note beside its place and pitch, read from a recording's curves or from the score: `../INPUTS.md`, the performer's block 1."""

import numpy as np

import phrases

LOUD = 3.0  # dB: where every note's upper quarter lies once its mark is taken away


def written(notes):
    """How each note is played when the score has no marks: runs slurred, repeated notes parted, detached ones cut short; (slurred, cut short, hard beginning less 0.5)."""
    on, off, key = notes.T
    rest, step = np.append(on[1:] - off[:-1], 100), np.append(np.diff(key), 0)
    return np.stack([(rest < 3) & (step != 0), (off - on < 20) & (rest >= 3), 0 * on], 1).astype(float)


def played(notes, x):
    """The same as `written`, but heard in the curves: slurred where the level dips by under 4 dB, hard where it rises by 24 dB and more within 60 ms."""
    out = written(notes)
    at = lambda t: int(np.clip(t / phrases.STEP, 0, len(x) - 1))
    for i, (on, off, _) in enumerate(notes):
        low = x[max(at(on) - 2, 0) : at(on) + 2, 1].min()
        out[i, 2] = np.clip((x[at(on) : at(on) + 4, 1].max() - low) / 24, 0, 1) - 0.5
        if i and on - notes[i - 1, 1] < 3:
            tops = [x[at(a) : at(b) + 1, 1].max() for a, b in (notes[i - 1, :2], (on, off))]
            out[i - 1, 0] = min(tops) - low < 4
    return out


def told(notes, length, loud, rise, swing, known=True, how=None, wide=8, printed=None):
    """The marks at each step of 0.02 s: the note's loudness, whether it is known, rise, swing (dB / 8), whether these are, and the loudness of the note before and the next two.
    `printed`: under which notes a rise is laid on, else all of a second and more."""
    t = np.arange(0, length, phrases.STEP) + (phrases.STEP - 1) / 2
    n = np.clip(np.searchsorted(notes[:, 0], t, side="right") - 1, 0, len(notes) - 1)
    long = notes[n, 1] - notes[n, 0] >= 100
    if printed is not None:
        long &= printed[n]
    how = written(notes) if how is None else how
    left = np.maximum(np.append(notes[1:, 0], notes[-1, 1] + 200)[n] - t, 0)
    at = lambda k: np.where((n + k >= 0) & (n + k < len(notes)), loud[np.clip(n + k, 0, len(notes) - 1)], loud[n])
    marks = np.stack([loud[n] / 8, 1 + 0 * t, rise[n] / 8 * long, swing[n] / 8 * long, long, at(-1) / 8, at(1) / 8, at(2) / 8, *how[n].T, 1 + 0 * t], 1)
    return np.concatenate([marks * known, np.log1p(left / 10)[:, None] / 3, np.minimum(left / 100, 2)[:, None]], 1)[:, :wide].astype(np.float32)


def measured(notes, level):
    """Each note's loudness (upper quarter of tenths of a second), rise and swing, from its curve, 50 steps a second."""
    out = []
    for on, off, _ in notes / [phrases.STEP, phrases.STEP, 1]:
        x = level[int(on) : max(int(off), int(on) + 2)]
        wide = min(5, len(x))
        tenths = 10 * np.log10(np.convolve(10 ** (x / 10), np.ones(wide) / wide, "valid"))
        slow = np.convolve(x[5:-5], np.hanning(23)[1:-1] / np.hanning(23).sum(), "valid") if len(x) >= 50 else np.zeros(3)
        third = max(len(slow) // 3, 1)
        out.append([np.quantile(tenths, 0.75 if len(x) > 15 else 1), slow[-third:].mean() - slow[:third].mean(), np.ptp(slow)])
    return np.array(out).T


def course(notes, loud, length, rate, glide=0.12, inside=None):
    """The written loudness over time, `rate` steps a second: one number over a note but `glide` s at either side, where it goes straight to the next one's.
    `inside`: for each note None, or how a swell written over it goes on from its mark, [[seconds after the note's beginning, dB over the mark]...], straight from point to point;
    it reaches the note but for the glides. The performer is told the mark alone, or it would swell as well."""
    at, of = [], []
    for (on, off, _), mark, swell in zip(notes / [100, 100, 1], loud, inside or [None] * len(notes)):
        inner = [on + glide, off - glide] if off - on > 4 * glide else [(on + off) / 2]
        if swell and len(inner) == 2:
            when, over = np.array(swell, float).T
            inner[1:1] = [on + t for t in when if inner[0] < on + t < inner[1]]
            of += (mark + np.interp(np.array(inner) - on, when, over)).tolist()
        else:
            of += [mark] * len(inner)
        at += inner
    return np.interp((np.arange(length) + 0.5) / rate, at, of)


def leaning(notes, level):
    """The straight line nearest each note's level but for `course`'s glides, dB from its beginning to its end; 0 under a second."""
    out = np.zeros(len(notes))
    for i, (on, off, _) in enumerate(notes / [phrases.STEP, phrases.STEP, 1]):
        a, b = int(on) + 6, int(off) - 6
        if off - on >= 50 and b <= len(level):
            out[i] = np.clip(np.polyfit(np.arange(b - a), level[a:b], 1)[0] * (off - on), -12, 12)
    return out


def line(notes, rise):
    """A rise in dB under each note as `course` takes a swell. The note's loudness stays its upper quarter, so the line passes that at three quarters of its height."""
    return [[[0, -r / 2 - abs(r) / 4], [long, r / 2 - abs(r) / 4]] if r else None for r, long in zip(rise, (notes[:, 1] - notes[:, 0]) / 100)]


def flat(x, notes, slope, usual=0.0, rise=None):
    """The curves less the notes' own loudness, and less the treble that goes with it (`slope`, dB brighter a dB louder); and that loudness, dB over `LOUD`.
    `usual`: dB of each note that the player has at its key anyway, which stay in the curves.
    `rise`: dB under each note, taken away with it as `line` has it."""
    x, all_ = x.copy(), np.zeros(len(notes))
    for _ in range(4):
        # Never over 12 dB in all, or a note that hardly sounds would be told as softer with every turn.
        loud = np.clip(all_ + measured(notes, x[:, 1])[0] - LOUD - usual, -12, 12) - all_
        less = np.where(x[:, 1] > -25, course(notes, loud, len(x), 50, inside=None if rise is None else line(notes, rise)), 0)
        x[:, 1] -= less
        x[:, 2] -= slope * less
        all_, rise = all_ + loud, None
    return x, all_
