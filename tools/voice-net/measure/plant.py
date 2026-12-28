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
