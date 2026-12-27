"""How near a rendered phrase is to the recording of the same phrase: the measures of README.md.

Sounds are mono arrays at measure.RATE, notes [on, off, key] in hundredths of a second.
"""

import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "curves"), str(HERE.parent)]
import measure  # noqa: E402
import moves  # noqa: E402
import scratch  # noqa: E402

BANDS = 40


def mel(f):
    return 2595 * np.log10(1 + f / 700)


def bands(x):
    """dB of 40 bands, 100 frames a second."""
    n = 2048
    power = np.abs(np.fft.rfft(measure.frames(x, n) * np.hanning(n))) ** 2
    hertz = np.fft.rfftfreq(n, 1 / measure.RATE)
    edge = np.linspace(mel(60), mel(12000), BANDS + 2)
    m = mel(hertz)
    shape = np.clip(np.minimum((m - edge[:-2, None]) / (edge[1:-1] - edge[:-2])[:, None], (edge[2:, None] - m) / (edge[2:] - edge[1:-1])[:, None]), 0, None)
    return 10 * np.log10(power @ shape.T + 1e-12)


def colour(ours, real, notes):
    """Measures 3, 5, and 6: dB."""
    a, b = bands(ours), bands(real)
    on = np.zeros(min(len(a), len(b)), bool)
    for x, y, _ in notes:
        on[int(x) : int(y)] = True
    a, b = a[: len(on)][on], b[: len(on)][on]
    # What lies 50 dB under the breath's own loudest band is the room and the microphone in one, nothing in the other.
    a, b = (np.maximum(x, np.percentile(x.max(1), 90) - 50) for x in (a, b))
    d = a - b
    still = d.mean(0)
    rest = d - still
    return {
        "colour in time": np.sqrt((rest**2).mean()),
        "colour at rest": np.sqrt(((still - still.mean()) ** 2).mean()),
        "all": np.sqrt(((d - d.mean()) ** 2).mean()),
    }


def quick(x):
    """dB of the whole and of what is high, 6 ms at a time, 100 frames a second."""
    n = 256
    power = np.abs(np.fft.rfft(measure.frames(x, n) * np.hanning(n))) ** 2
    hertz = np.fft.rfftfreq(n, 1 / measure.RATE)
    of = lambda low, top: 10 * np.log10(power[:, (hertz > low) & (hertz < top)].sum(1) + 1e-12)
    return of(60, 12000), of(5000, 14000)


def slowness(x, notes):
    """How slowly notes begin after a rest of 50 ms and more: how far the level lies under the note's body from 50 ms before its beginning to 150 ms after, in ms, 20 dB
    counting whole. Steadier from draw to draw than `starts`' rise, which does not see an attack that fades in slowly; beside it, so that no older verdict moves."""
    level, _ = quick(x)
    out, before = [], -100.0
    for on, off, _ in notes:
        on, off = int(on), int(min(off, len(level)))
        if off - on >= 15 and on - before >= 5:
            body = np.median(level[on + (off - on) // 3 : off - 3])
            out.append(float(10 * np.clip(body - level[max(on - 5, 0) : on + 15], 0, 20).sum() / 20))
        before = off
    return {"slowness": out}


def starts(x, notes):
    """Measure 2: {name: values}."""
    level, high = quick(x)
    out = {"rise": [], "dip": [], "noise at a start": []}
    before = -100.0
    for on, off, _ in notes:
        on, off = int(on), int(min(off, len(level)))
        if off - on < 15:
            before = off
            continue
        body = np.median(level[on + (off - on) // 3 : off - 3])
        if on - before > 15:
            seen = level[max(on - 20, 0) : on + min(40, off - on)]
            loud = np.flatnonzero(seen > body - 3)
            if len(loud):
                quiet = np.flatnonzero(seen[: loud[0] + 1] < body - 20)
                out["rise"].append(10.0 * (loud[0] - (quiet[-1] if len(quiet) else 0)))
        elif on - before < 5:
            out["dip"].append(body - level[max(on - 6, 0) : on + 8].min())
        middle = slice(on + (off - on) // 3, off - 3)
        out["noise at a start"].append((high - level)[on : on + 6].max() - np.median((high - level)[middle]))
        before = off
    return out


def noise(path, notes):
    """Measure 4: dB of what lies between the partials, held and at changes, three bands each."""
    found = scratch.scratch(str(path), np.array(notes, float))
    return np.array(found["held"][:3] + found["change"][:3])


def crowd(each):
    """The values of many breaths together."""
    names = each[0].keys()
    return {k: np.array([v for one in each for v in one[k] if np.isfinite(v)], float) for k in names}


def distance(ours, real):
    """Mean over measures of the distance over the real ones' spread, and each."""
    far = {k: moves.apart(ours[k], real[k]) / max(real[k].std(), 1e-6) for k in real if len(real[k]) >= 8 and len(ours[k]) >= 5}
    return float(np.mean(list(far.values()))), far
