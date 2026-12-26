"""Whether scratch.py reads the noise that is there: made-up voices with a known noise between their partials.

    scratch_check.py       108 voices: 85 to 660 Hz; steady, with vibrato, gliding, a scale; noise 20, 30, 40 dB down

It fails if `between` or `held` is off by more than 1 dB at 200 to 1200 Hz, or in the band over it where the noise is no more
than 30 dB down: a man's recording has 15 to 25 there. One voice is known to be off by a little more, and named in LIMIT: under
100 Hz, with a vibrato, `held` is not to be trusted where it reads less than -38.
"""

import sys
import tempfile
from multiprocessing import Pool
from pathlib import Path

import numpy as np
from scipy.io import wavfile

import scratch
from scratch import BANDS, POINTS, along, measure

RATE, LONG, NOTE = measure.RATE, 4.0, 0.4  # samples a second; seconds of a voice and of a scale's note
LIMIT = {(85, "vibrato", 40): 1.5}
STEPS = np.array([0, 2, 4, 5, 7, 5, 4, 2, 0, 0])


def voice(first, kind, down):
    """The tone, the noise, the true key 100 times a second, and the notes."""
    t = np.arange(int(LONG * RATE)) / RATE
    key = 0.8 * np.sin(2 * np.pi * 5.5 * t) * (kind in ("vibrato", "scale")) + 4 * t / LONG * (kind == "glide")
    notes = [[0, 100 * LONG, 0]]
    if kind == "scale":
        n = np.minimum((t / NOTE).astype(int), 9)
        share = np.clip((t / NOTE - n) / 0.25, 0, 1)
        share = share**2 * (3 - 2 * share)
        key = key + STEPS[np.maximum(n - 1, 0)] * (1 - share) + STEPS[n] * share
        notes = [[100 * NOTE * k, 100 * NOTE * (k + 1), 0] for k in range(10)]
    hertz = first * 2 ** (key / 12)
    turns = np.cumsum(hertz) / RATE
    mouth = lambda f: 0.01 + sum(g / np.sqrt(1 + ((f - at) / w) ** 2) for at, w, g in ((600, 90, 1), (1050, 100, 0.5), (2700, 140, 0.2), (3400, 200, 0.1)))
    tone = sum(mouth(k * hertz) * k**-0.8 * np.cos(2 * np.pi * k * turns + 0.3 * k * k) * (k * hertz < 15000) for k in range(1, int(9000 / first)))
    f = np.fft.rfftfreq(len(t), 1 / RATE)
    noise = np.fft.irfft(np.fft.rfft(np.random.default_rng(0).standard_normal(len(t))) * mouth(f) * np.maximum(f / first, 1) ** -0.8, len(t))
    noise *= np.sqrt((tone**2).mean() / (noise**2).mean()) * 10 ** (-down / 20)
    edge = np.minimum(1, np.minimum(t, LONG - t) / 0.05)
    return tone * edge, noise * edge, 69 + 12 * np.log2(hertz[:: measure.HOP] / 440), notes


def truth(tone, noise, key, cycles):
    """dB of the noise alone in the gaps over all at the partials, along the true pitch."""
    n = cycles * POINTS
    near = np.arange(n // 2 + 1) % cycles
    if cycles == scratch.CYCLES:
        at, gap = (near <= 2) | (near >= cycles - 2), (near >= cycles // 4) & (near <= 3 * cycles // 4)
    else:
        at, gap = (near <= 1) | (near >= cycles - 1), (near >= 3) & (near <= cycles - 3)

    def power(x):
        y, seconds, _ = along(x, key)
        starts = np.arange(n, len(y) - 2 * n, n // 4)
        p = np.abs(np.fft.rfft(np.stack([y[s : s + n] for s in starts]) * np.hanning(n))) ** 2
        first = 440 * 2 ** ((np.interp(100 * seconds[starts + n // 2], np.arange(len(key)), key) - 69) / 12)
        return p, np.arange(n // 2 + 1)[None] / cycles * first[:, None]

    (a, hertz), (b, _) = power(tone), power(noise)
    where = [(hertz >= low) & (hertz < high) for low, high in BANDS]
    return np.array([10 * np.log10((b * (w & gap)).sum() * cycles / gap[:cycles].sum() / ((a + b) * (w & at)).sum()) for w in where])


def one(job):
    tone, noise, key, notes = voice(*job)
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "x.wav"
        x = tone + noise
        wavfile.write(path, RATE, (0.5 * x / np.abs(x).max()).astype(np.float32))
        got = scratch.scratch(path, notes)
    long, short = truth(tone, noise, key, scratch.CYCLES), truth(tone, noise, key, scratch.SHORT)
    return job, long, np.array([got[f"{a}-{b}"][0] for a, b in BANDS]) - long, np.array(got["held"]) - short


if __name__ == "__main__":
    jobs = [(f, k, d) for d in (20, 30, 40) for k in ("steady", "vibrato", "glide", "scale") for f in (85, 110, 125, 140, 165, 220, 330, 440, 660)]
    bad = 0
    with Pool(6) as pool:
        for (f, kind, down), true, between, held in pool.imap(one, jobs):
            wrong = [not (abs(e[b]) <= LIMIT.get((f, kind, down), 1)) for e in (between, held) for b in ((0, 1) if down <= 30 else (0,))]
            bad += any(wrong)
            show = lambda e: " ".join(f"{v:+6.1f}" for v in e[:2])
            print(f"{f:4} Hz {kind:8} noise -{down} | true {show(true)} | between off by {show(between)} | held {show(held)}", "WRONG" if any(wrong) else "")
    print(f"{len(jobs)} voices, {bad} wrong")
    sys.exit(bool(bad))
