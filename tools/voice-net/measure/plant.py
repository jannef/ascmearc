"""Faults of a known size, laid on a clean sound at RATE that was brought to SOUNDING."""
import numpy as np

from sound import RATE, SOUNDING

amp = lambda decibel: SOUNDING * 10 ** (decibel / 20)


def click(x, at, size):
    y = x.copy()
    y[int(at * RATE)] += amp(size)
    return y


def cut(x, at, size):
    """A step of so many dB that dies in 10 ms."""
    y = x.copy()
    i, n = int(at * RATE), RATE // 20
    y[i : i + n] += amp(size) * np.exp(-np.arange(n) / (0.01 * RATE))[: len(y) - i]
    return y


def coloured(n, low, high, seed):
    f = np.fft.rfftfreq(n, 1 / RATE)
    z = np.fft.rfft(np.random.default_rng(seed).normal(size=n)) * ((f >= low) & (f < high))
    y = np.fft.irfft(z, n)
    return y / np.sqrt((y**2).mean())


def only(x, low, high):
    """What of x lies in a band, cut off steeply."""
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x) * ((f >= low) & (f < high)), len(x))


def hiss(x, at, size, long=0.12, front=0.02, low=4000, high=11000, seed=1, shut=0.0):
    """Noise of `size` dB (rms) beside the voice, in place of the voice, which is silent `shut` s before it as well."""
    y = x.copy()
    n, k = int(long * RATE), int(front * RATE)
    a = int(at * RATE)
    noise = coloured(n, low, high, seed) * amp(size)
    ramp = np.ones(n)
    ramp[:k] = 10 ** (np.linspace(-40, 0, k) / 20) if k else 1
    ramp[-k or n :] *= 10 ** (np.linspace(0, -40, k) / 20) if k else 1
    fade = np.r_[np.linspace(1, 0, 240), np.zeros(int(shut * RATE) + n - 480), np.linspace(0, 1, 240)]
    b = a - int(shut * RATE)
    y[b : b + len(fade)] *= fade
    y[a : a + n] += noise * ramp
    return y


HISS = ((100, 1000), (1000, 2500), (2500, 4000), (4000, 6000), (6000, 9000), (9000, 14000))


def voice(hertz, time, strength, beat, under, seed, seconds=0.9):
    """A made voice with a vibrato, whose periods differ at random in time and strength (sd, as shares), in hiss that lies `under` dB (one for
    each band of HISS) under it and whose power swells by `beat` with the pulses."""
    rng, n = np.random.default_rng(seed), int(seconds * RATE)
    f = hertz * 2 ** (30 / 1200 * np.sin(2 * np.pi * 5.5 * np.arange(n) / RATE + seed))
    period = np.floor(np.cumsum(f) / RATE).astype(int)
    phase = np.cumsum(f * (1 + time * rng.normal(size=period[-1] + 9)[period])) / RATE
    period, x = np.floor(phase).astype(int), np.zeros(n)
    for h in range(1, int(14500 / hertz)):
        x += np.cos(2 * np.pi * h * phase) * (h * hertz / 500 + 1) ** -1.2
    x *= 1 + strength * rng.normal(size=period[-1] + 9)[period]
    x *= SOUNDING / np.sqrt((x**2).mean())
    y = x.copy()
    for (low, high), under in zip(HISS, under):
        size = np.sqrt((only(x, low, high) ** 2).mean()) * 10 ** (-under / 20)
        y += coloured(n, low, high, 7 * seed + low) * np.sqrt(1 + beat * np.cos(2 * np.pi * phase)) * size
    return np.r_[np.zeros(RATE // 10), y, np.zeros(RATE // 10)]
