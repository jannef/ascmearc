"""Noise under held notes: what does not come again from one period to the next, with the pitch's own movement taken out.

A note is a stretch of 0.25 s or more whose pitch stays within 1.5 semitones of its middle. Its pitch is tracked, made sure on its first
five partials, and the note is bent to one steady pitch. Then a period less the mean of its two neighbours is the noise (times 1.5): an
even swell or change of colour cancels out. A rough or creaky voice counts as noisy. Where
the noise is about as strong as the tone no pitch is found, so that the noisiest notes are left out. A hall and other voices count as noise.
kHz a-b  dB: the tone over the noise in this band; key: MIDI; wander: cents, the pitch's sd; level: dB beside the sound's usual loudness"""
import numpy as np
from scipy.signal import butter, resample_poly, sosfiltfilt

from sound import RATE, SOUNDING, band, db

BANDS = ((100, 1000), (1000, 2500), (2500, 6000), (6000, 9000), (9000, 14000))
NAMES = [f"kHz {a / 1000:g}-{b / 1000:g}" for a, b in BANDS]
SLOW, STEP, LONG = RATE // 4, 120, 480  # the track: 12 kHz, each 10 ms, 40 ms at a time
LEAST, FAR = 25, 1.5  # frames; semitones
UP = 4


def track(x, low=60, high=1100):
    """Hz each 10 ms, 0 where nothing repeats."""
    y = sosfiltfilt(butter(4, 1500, "low", fs=RATE, output="sos"), x)[::4]
    most = SLOW // low + 2
    count = max((len(y) - LONG - most) // STEP, 0)
    hertz = np.zeros(count)
    for n in range(count):
        a = y[n * STEP : n * STEP + LONG]
        if (a * a).mean() < SOUNDING**2 * 1e-3:
            continue
        piece = y[n * STEP : n * STEP + LONG + most]
        size = 2048
        c = np.fft.irfft(np.fft.rfft(piece, size) * np.conj(np.fft.rfft(a, size)), size)[:most]
        total = np.cumsum(np.r_[0, piece**2])
        c = c / np.sqrt((total[LONG : LONG + most] - total[:most]) * (a @ a) + 1e-18)
        first = SLOW // high
        inner = c[first : most - 1]
        tops = np.where((inner > c[first - 1 : most - 2]) & (inner >= c[first + 1 : most]))[0] + first
        tops = tops[c[tops] > max(0.75, 0.93 * c[tops].max())] if len(tops) else tops
        if len(tops):
            k = tops[0]
            l, m, r = c[k - 1 : k + 2]
            hertz[n] = SLOW / (k + 0.5 * (l - r) / (l - 2 * m + r - 1e-12))
    return hertz


def notes(hertz):
    key = 12 * np.log2(np.maximum(hertz, 1) / 440) + 69
    out, i = [], 0
    while i < len(hertz):
        j = i
        low = high = key[i]
        while j < len(hertz) and hertz[j] and max(high, key[j]) - min(low, key[j]) < 2 * FAR and (j == i or abs(key[j] - key[j - 1]) < 1):
            low, high = min(low, key[j]), max(high, key[j])
            j += 1
        if j - i >= LEAST:
            out.append((i, j))
        i = max(j, i + 1)
    return out


def sure(x, hertz):
    """The pitch at every sample, mended by how the phases of the first five partials go on."""
    f = hertz
    low = butter(2, 30, "low", fs=RATE, output="sos")
    for _ in range(2):
        phase = 2 * np.pi * np.cumsum(f) / RATE
        up = down = 0
        for h in range(1, 6):
            z = x * np.exp(-1j * h * phase)
            z = sosfiltfilt(low, z.real) + 1j * sosfiltfilt(low, z.imag)
            turn = np.imag(np.conj(z[:-1]) * z[1:])
            up, down = up + h * turn, down + h * h * np.abs(z[1:]) ** 2
        off = np.r_[0, up / (down + 1e-12)] * RATE / (2 * np.pi)
        f = f + np.clip(off, -0.03 * f, 0.03 * f)
    return f


def find(sound):
    x, out = sound.x, []
    hertz = track(x)
    centre = LONG * 4 // 2
    for i, j in notes(hertz):
        at = np.arange(i, j) * STEP * 4 + centre
        a, b = at[0], at[-1]
        edge = min(a, len(x) - b, 2400)
        t = np.arange(a - edge, b + edge)
        f = sure(x[t], np.interp(t, at, hertz[i:j]))[edge : len(t) - edge]
        middle = np.median(f)
        period = RATE * UP // int(round(middle)) if middle > 1 else 0
        steady = RATE * UP / period  # a whole number of samples a period
        fine = resample_poly(x[a - edge : b + edge], UP, 1)[edge * UP : (b - a + edge) * UP]
        phase = np.cumsum(np.interp(np.arange(len(fine)) / UP, np.arange(len(f)), f)) / (RATE * UP)
        n = int(phase[-1] * period)
        y = np.interp(np.arange(n) / period, phase, fine)
        if n < 6 * period + RATE * UP // 10:
            continue
        rest = y[period:-period] - (y[: -2 * period] + y[2 * period :]) / 2
        cut = RATE * UP // 40
        level = []
        for low, high in BANDS:
            if high > sound.top * 1.02:
                level.append(np.nan)
                continue
            sos = butter(4, [low, high], "band", fs=RATE * UP, output="sos")
            piece = RATE * UP // 20
            powers = []
            for z in (y[period:-period], rest):
                z = sosfiltfilt(sos, z)[cut:-cut] if len(z) > 4 * cut else sosfiltfilt(sos, z)
                m = max(len(z) // piece, 1)
                powers.append((z[: m * piece].reshape(m, -1) ** 2).mean(1))
            bad = np.maximum(powers[1] / 1.5, 1e-14)
            level.append(float(np.median(db(np.maximum(powers[0] - bad, bad * 1e-2) / bad))))
        cents = 1200 * np.log2(f / middle)
        out.append({"at": a / RATE, "seconds": (b - a) / RATE, "key": 12 * np.log2(middle / 440) + 69, "wander": cents.std(),
                    "level": float(db((x[a:b] ** 2).mean() / SOUNDING**2)), **dict(zip(NAMES, level))})
    return out
