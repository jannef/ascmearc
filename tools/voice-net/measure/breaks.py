"""Breaks: jumps that the sound just before and after does not foretell (a click, a splice).

A predictor of 48 samples is fitted to each 100 ms; what it can't foretell is white for a voice, and a jump stands out of it with the
predictor's own shape, by which it is searched and its height read.
size  dB: the jump's height, beside the sound's usual loudness; a step that dies away reads 6 dB low
over  dB: the same beside the middle of what stands so in the 40 ms around, that is how bare it lies
Only jumps 20 dB over what is around are told: a click under a loud vowel or a hiss is not, and is hardly heard. Real plosives count too."""
import numpy as np
from scipy.linalg import solve_toeplitz
from scipy.signal import lfilter

from sound import RATE, SOUNDING, db

ORDER, PIECE, SHORT = 48, 2400, 24
LEAST_OVER, LEAST_SIZE = 20.0, -50.0


def heights(x):
    """The height of the jump that would explain best what is not foretold around each sample."""
    out = np.zeros(len(x))
    window = np.hanning(2 * PIECE)
    padded = np.r_[np.zeros(PIECE), x, np.zeros(2 * PIECE)]
    for s in range(PIECE, PIECE + len(x), PIECE):
        g = padded[s - PIECE // 2 : s + PIECE + PIECE // 2] * window
        a = np.fft.irfft(np.abs(np.fft.rfft(g, 2 * len(g))) ** 2)[: ORDER + 1]
        a[0] = a[0] * (1 + 1e-6) + 1e-9
        shape = np.r_[1, -solve_toeplitz(a[:ORDER], a[1:])]
        e = lfilter(shape, [1], padded[s - 4 * ORDER : s + PIECE + ORDER])
        m = np.convolve(e, shape[::-1], "valid")[4 * ORDER :] / (shape @ shape)  # m[0] is for the sample s
        n = min(PIECE, len(x) - (s - PIECE), len(m))
        out[s - PIECE : s - PIECE + n] = m[:n]
    return out


def find(sound):
    """One in 40 ms at most: at (s), size (dB), over (dB)."""
    m = np.abs(heights(sound.x))
    n = len(m) // SHORT
    top = m[: n * SHORT].reshape(n, SHORT).max(1)
    reach = int(0.04 * RATE / SHORT)
    around = np.lib.stride_tricks.sliding_window_view(np.pad(top, reach, mode="reflect"), 2 * reach + 1)
    around = np.median(around, 1) + SOUNDING * 1e-4  # -80 dB: a floor for digital silence
    size, over = db((top / SOUNDING) ** 2), db((top / around) ** 2)
    found = []
    for i in np.where((over > LEAST_OVER) & (size > LEAST_SIZE))[0]:
        one = dict(at=(i * SHORT + int(np.argmax(m[i * SHORT : (i + 1) * SHORT]))) / RATE, size=float(size[i]), over=float(over[i]))
        if found and one["at"] - found[-1]["at"] < 0.04:
            if one["size"] > found[-1]["size"]:
                found[-1] = one
        else:
            found.append(one)
    return found
