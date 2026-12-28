"""Hisses and stops: every time the highs swell and go again, found in the sound alone, so that people and ours are found alike.

A swell is a top of the course of 4 to 11 kHz (windows of 4 ms, each ms) that stands 10 dB over a dip on each side within 0.4 s.
It is a hiss where 4 to 9 kHz are 5 dB over 1 to 2.5 kHz (s, z, ʃ, ç, tʃ; f and x are mostly missed), a stop where it comes in at most
20 ms out of a closure 15 dB deep, and else a bright vowel, which is left out.
kHz a-b  dB: a band's strength over the loudest 15 ms, beside the voice's usual loudness in the 3 s around (not the next vowel's)
front    ms from 15 dB under its full strength, the mean of its middle half, to 3 under it
long     ms within 10 dB of the top
tail     ms from the top to 15 dB under it
after 45 dB: 45 ms after the top, beside the top
closed   dB of the quietest 10 ms in the 80 ms before it, in 1 to 11 kHz, under the top: how well a stop is shut
unrest   dB: how the course sways (its steps of 5 ms) within 10 dB of the top"""
import numpy as np
from scipy.signal import argrelmax

from sound import RATE, SOUNDING, band, course, db, usual

MS = RATE // 1000
BANDS = ((1000, 2500), (2500, 4000), (4000, 6000), (6000, 9000), (9000, 12000), (12000, 16000))
THIRDS = 2000 * 2 ** (np.arange(10) / 3)
STANDS, LEAST = 10.0, -45.0
NAMES = [f"kHz {a / 1000:g}-{b / 1000:g}" for a, b in BANDS]


def find(sound):
    x = sound.x
    highs = db(course(band(x, 4000, 11000), 4 * MS, MS) / SOUNDING**2)
    broad = np.maximum(db(course(band(x, 1000, 11000), 10 * MS, MS) / SOUNDING**2), -80)
    voice = usual(x)
    bands = [course(band(x, *b), 15 * MS, MS) if b[1] <= sound.top * 1.02 else None for b in BANDS]
    smooth = np.convolve(highs, np.hanning(17)[1:-1] / np.hanning(17).sum(), "same")
    found, last = [], -99
    for i in argrelmax(smooth, order=15)[0]:
        i = max(i - 10, 0) + int(np.argmax(highs[max(i - 10, 0) : i + 11]))
        top = highs[i]
        if top < LEAST or i - last < 15:
            continue
        before, after = highs[max(i - 400, 0) : i + 1][::-1], highs[i : i + 401]
        reach = [int(np.argmax(np.r_[side, 999] > top + 1)) for side in (before, after)]  # up to a louder one
        if any(side[: max(r, 1)].min() > top - STANDS for side, r in zip((before, after), reach)):
            continue
        under = lambda side, by: int(np.argmax(np.r_[side, -999] < top - by))
        up3, up10, down10 = under(before, 3), under(before, 10), under(after, 10)
        shut = broad[max(i - up10 - 80, 0) : max(i - up3, 1)]
        closed = broad[max(i - 5, 0) : i + 6].max() - shut.min() if len(shut) else np.nan
        level = [np.nan if b is None else db(b[max(i - 7, 0) : i + 8].max() / SOUNDING**2) - voice[min(i // 50, len(voice) - 1)] for b in bands]
        a, b = i - up10, i + down10 + 1
        full = db((10 ** (highs[a + (b - a) // 4 : b - (b - a) // 4] / 10)).mean())
        low = np.where(highs[max(a - 200, 0) : a + 1] < full - 15)[0]
        begun = max(a - 200, 0) + low[-1] if len(low) else None
        front = np.nan if begun is None else int(np.argmax(highs[begun : b] >= full - 3))
        sharp = np.nanmax(level[2:4]) - level[0]
        if sharp >= 5 and not (up10 + down10 < 35 and closed >= 15):
            kind = "hiss"
        elif closed >= 15 and front <= 20 and sharp >= -12 and up10 + down10 < 90:
            kind = "stop"
        else:
            continue
        last = i
        a, b = max(i - min(up3, 15), 0) * MS, (i + min(under(after, 3), 15) + 1) * MS
        piece = x[a:b] * np.hanning(b - a)
        f, power = np.fft.rfftfreq(4096, 1 / RATE), np.abs(np.fft.rfft(piece, 4096)) ** 2
        shape = db(np.array([power[(f >= c / 2 ** (1 / 6)) & (f < c * 2 ** (1 / 6))].mean() for c in THIRDS]))
        own = highs[max(i - up10, 0) : i + down10 : 5]
        found.append({"at": i / 1000, "kind": kind, **dict(zip(NAMES, level)), "front": front, "long": up10 + down10, "tail": under(after, 15),
                      "after 45": highs[min(i + 45, len(highs) - 1)] - top, "closed": closed,
                      "unrest": float(np.std(np.diff(own))) if len(own) > 4 else np.nan, "shape": shape - shape.mean()})
    return found


def unlike(found, draws=200):
    """dB: how unlike the most alike of eight of its hisses are, in thirds of an octave; None with fewer than eight."""
    shapes = np.array([h["shape"] for h in found if h["kind"] == "hiss"])
    if len(shapes) < 8:
        return None
    far = np.sqrt(((shapes[:, None] - shapes[None]) ** 2).mean(-1)) + 999 * np.eye(len(shapes))
    rng = np.random.default_rng(1)
    picks = [rng.choice(len(shapes), 8, replace=False) for _ in range(draws)]
    return float(np.median([np.median(far[np.ix_(p, p)].min(1)) for p in picks]))
