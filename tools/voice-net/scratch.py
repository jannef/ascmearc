"""How scratchy a sung sound is: what its cycles do that the last ones did not.

    scratch.py FILE.wav...

From Python, `scratch(path, notes)` also takes the notes sung ([on, off, key], in hundredths of a second), and then reads `held`
and `change` too. The pitch is always read from the sound itself, for a recording and for a network alike: a network that sings
a measured pitch follows it exactly, the singer did not, and would be read noisier by it. scratch_check.py tries it all on
made-up voices whose noise is known.

The sound is read along its own pitch, so that a vibrato's partials stand still. For each band:
  between   dB of what lies in the middle half of the gaps between the partials, over the partials (windows of 16
            cycles): hiss, roughness, clicks
  slow      dB the band's strength swings from cycle to cycle at 15 to 60 Hz: a crackle, a gargle
  fast      the same at 60 to 250 Hz: harshness
  held      as `between`, in held notes only: from 100 ms after a note's beginning to 50 ms before its end (windows of 8 cycles)
  change    the same in the first 100 ms after one note follows another in a breath. In recordings the gaps fill there; a
            breath's first note is not among them
And first, for the whole sound:
  timing    % of a cycle that the partials' places jump, faster than 60 Hz
  shared    how much of that all partials do together, 0 to 1. Breath moves each partial by itself: real voices have
            0.1. A pulse that comes early or late (`life.jitter`) moves them all: a voice of that has 0.4 and more.
            Both are the middle of windows of 0.1 s.
  above     dB of 4.5 to 14 kHz over 2.5 to 4.5 kHz. Real sopranos have -14 to -12; near 0 the treble lies bare.
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent / "curves"))
import measure  # noqa: E402

BANDS = [(200, 1200), (1200, 3000), (3000, 6000), (6000, 12000)]
CYCLES, POINTS = 16, 128  # cycles in a window, samples a cycle
# Hz. With a floor of 130 a man's low notes were lost, or read an octave up and every other partial taken for noise. A lower one
# than needed reads the pitch over a longer time, and rounds a vibrato's tops off: the lowest notes of the lessons are 85 Hz.
LOWEST, HIGHEST = 75, 1300
SHORT = 8  # cycles in a window for `held` and `change`
REST = 15  # hundredths of a second without a note that part two breaths


def along(x, key):
    """The sound with POINTS samples in each of its cycles, and each cycle's place and pitch."""
    from scipy.interpolate import CubicSpline
    from scipy.signal import resample_poly

    x = resample_poly(x, 4, 1)
    rate = measure.RATE * 4
    hertz = 440 * 2 ** ((np.interp(np.arange(len(x)) / (4 * measure.HOP), np.arange(len(key)), key) - 69) / 12)
    turns = np.cumsum(hertz) / rate
    at = np.interp(np.arange(0, turns[-1], 1 / POINTS), turns, np.arange(len(x)))
    return CubicSpline(np.arange(len(x)), x)(at) if len(x) < 4e6 else np.interp(at, np.arange(len(x)), x), at / rate, hertz


def notes_noise(y, seconds, straight, loud, notes):
    """`held` and `change` for each band, dB."""
    n = SHORT * POINTS
    bins = np.arange(n // 2 + 1)
    near = bins % SHORT
    tone, gap = (near <= 1) | (near >= SHORT - 1), (near >= 3) & (near <= SHORT - 3)
    found = {"held": np.zeros((len(BANDS), 2)), "change": np.zeros((len(BANDS), 2))}
    on, off = np.array(notes, float).T[:2]
    follows = np.append(False, on[1:] - off[:-1] < REST)
    for a in range(0, len(y) - n, n // 4):
        at = 100 * seconds[a + n // 2]
        k = np.searchsorted(on, at, side="right") - 1
        if k < 0 or at > off[k] or not loud[int(100 * seconds[a]) : int(100 * seconds[a + n]) + 1].all():
            continue
        if at - on[k] < 10:
            if not follows[k]:
                continue
            which = "change"
        elif off[k] - at >= 5:
            which = "held"
        else:
            continue
        power = np.abs(np.fft.rfft(y[a : a + n] * np.hanning(n))) ** 2
        hertz = bins / SHORT * 440 * 2 ** ((np.interp(at, np.arange(len(straight)), straight) - 69) / 12)
        for band, (low, high) in enumerate(BANDS):
            where = (hertz >= low) & (hertz < high)
            found[which][band] += power[where & gap].sum() * SHORT / gap[:SHORT].sum(), power[where & tone].sum()
    return {k: [float(10 * np.log10(g / t)) if g > 0 and t > 0 else np.nan for g, t in v] for k, v in found.items()}


def scratch(path, notes=None):
    x = measure.read(path)
    level, _ = measure.level_and_bright(x)
    key, _ = measure.pitch(x, level, LOWEST, HIGHEST)
    ok = ~np.isnan(key)
    loud = ok & (level > np.percentile(level[ok], 80) - 15)
    straight = np.interp(np.arange(len(key)), np.flatnonzero(ok), key[ok])
    y, seconds, hertz = along(x, straight)
    n = CYCLES * POINTS
    window = np.hanning(n)
    starts = np.arange(0, len(y) - n, n // 4)
    # Whole windows inside a sung stretch only: an onset is no scratch.
    inside = [loud[int(100 * seconds[s]) : int(100 * seconds[s + n]) + 1].all() for s in starts]
    starts = starts[inside]
    power = np.abs(np.fft.rfft(np.stack([y[s : s + n] for s in starts]) * window)) ** 2
    bins = np.arange(power.shape[1])
    near = bins % CYCLES
    tone, gap = (near <= 2) | (near >= CYCLES - 2), (near >= CYCLES // 4) & (near <= 3 * CYCLES // 4)
    first = 440 * 2 ** ((np.array([np.interp(100 * seconds[s + n // 2], np.arange(len(straight)), straight) for s in starts]) - 69) / 12)
    # Each cycle by itself: its partials' powers, and how each band's sum moves.
    whole = len(y) // POINTS
    each = np.abs(np.fft.rfft(y[: whole * POINTS].reshape(whole, POINTS))) ** 2
    pitch = np.interp(seconds[::POINTS][:whole] * 100, np.arange(len(straight)), straight)
    hertz = 440 * 2 ** ((pitch - 69) / 12)
    sung = loud[np.minimum((100 * seconds[::POINTS][:whole]).astype(int), len(loud) - 1)]
    out = {"above": above(x), "timing": timing(y[: whole * POINTS].reshape(whole, POINTS), hertz, sung)}
    for low, high in BANDS:
        where = (bins[None] / CYCLES * first[:, None] >= low) & (bins[None] / CYCLES * first[:, None] < high)
        t, g = (power * (where & tone)).sum(1), (power * (where & gap)).sum(1) * CYCLES / (CYCLES // 2 + 1)
        db = lambda p: 10 * np.log10(np.maximum(p, 1e-20))
        # A partial enters a band by degrees, or a vibrato would swing it.
        at = np.arange(each.shape[1])[None] * hertz[:, None]
        share = np.clip((at - low * 0.8) / (0.4 * low), 0, 1) * np.clip((high * 1.2 - at) / (0.4 * high), 0, 1)
        course = db((each * share).sum(1))
        out[f"{low}-{high}"] = (db(g.sum() / t.sum()), *(swing(course, hertz, sung, *of) for of in ((15, 60), (60, 250))))
    return out | (notes_noise(y, seconds, straight, loud, notes) if notes is not None else {})


def stretches(sung, hertz):
    """The sung stretches of 0.15 s and more: from, to, cycles a second, and the cycles to leave out at each end."""
    edge = np.flatnonzero(np.diff(np.concatenate([[0], sung.astype(int), [0]])))
    for a, b in zip(edge[::2], edge[1::2]):
        rate = hertz[a:b].mean()
        if b - a >= 0.15 * rate:
            yield a, b, rate, int(0.03 * rate)


def between(x, rate, low, high):
    """What of a course of one value a cycle lies between two rates."""
    f = np.fft.rfftfreq(len(x), 1 / rate)
    keep = ((f >= low) & (f < high)).reshape(-1, *[1] * (x.ndim - 1))
    return np.fft.irfft(np.fft.rfft(x, axis=0) * keep, len(x), axis=0)


def swing(course, hertz, sung, low, high):
    """dB that a course swings between two rates."""
    parts = []
    for a, b, rate, rim in stretches(sung, hertz):
        x = course[a:b] - np.linspace(course[a], course[b - 1], b - a)
        parts.append(between(x, rate, low, high)[rim:-rim])
    return float(np.sqrt(2 * np.mean(np.concatenate(parts) ** 2))) if parts else np.nan


def timing(cycles, hertz, sung):
    """How much the partials' places jump, in % of a cycle, and how much of it they do together."""
    jumps, shares = [], []
    for a, b, rate, rim in stretches(sung, hertz):
        n = np.arange(1, min(40, int(8000 / rate) + 1))
        c = np.fft.rfft(cycles[a:b])[:, n]
        phase = between(np.unwrap(np.angle(c), axis=0), rate, 60, rate)[rim:-rim]
        weight = (np.abs(c) ** 2).mean(0) ** 0.3  # about as loud as each is heard
        late = (phase * n * weight).sum(1) / (n * n * weight).sum()
        together, all_ = ((late[:, None] * n) ** 2 * weight).sum(1), (phase**2 * weight).sum(1)
        size = int(0.1 * rate)
        for k in range(0, len(late) - size, size):
            jumps.append(np.sqrt(np.mean(late[k : k + size] ** 2)) / (2 * np.pi) * 100)
            shares.append(together[k : k + size].sum() / all_[k : k + size].sum())
    # The middle one: a breath's few cycles of beginning and end would else outweigh all its held notes.
    return (float(np.median(jumps)), float(np.median(shares))) if jumps else (np.nan, np.nan)


def above(x):
    """dB of 4.5 to 14 kHz over 2.5 to 4.5 kHz, where a singer's ring lies."""
    n = 2048
    power = np.abs(np.fft.rfft(np.lib.stride_tricks.sliding_window_view(x, n)[:: measure.HOP] * np.hanning(n))) ** 2
    whole, f = power.sum(1), np.fft.rfftfreq(n, 1 / measure.RATE)
    power = power[whole > np.percentile(whole, 80) / 30].mean(0)
    return float(10 * np.log10(power[(f >= 4500) & (f < 14000)].sum() / power[(f >= 2500) & (f < 4500)].sum()))


if __name__ == "__main__":
    print(f"{'':44}{'timing':>8}{'shared':>7}{'above':>7}" + "".join(f"{f'{a}-{b} Hz':>22}" for a, b in BANDS))
    print(f"{'':66}" + f"{'between':>8}{'slow':>7}{'fast':>7}" * len(BANDS))
    for path in sys.argv[1:]:
        got = scratch(path)
        a, b = got.pop("timing")
        c = got.pop("above")
        print(f"{Path(path).stem[:44]:44}{a:8.3f}{b:7.2f}{c:7.1f}" + "".join(f"{a:8.1f}{b:7.2f}{c:7.2f}" for a, b, c in got.values()))
