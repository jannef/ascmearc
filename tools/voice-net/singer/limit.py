"""The last guard before anyone's ears: no moment of a sung file far louder than its middle.

    python limit.py FILE.wav...     how much louder than its middle each file's loudest 0.1 s and its peak are

Measured on 519 recordings of real singing: the loudest 0.1 s lies 9.5 dB over the middle in half of them and 18 in one of
twenty (mostly swells from nothing), the peak 17 and 25. The bounds are set a little below the latter.
"""
import sys

import numpy as np
from scipy.ndimage import minimum_filter1d, uniform_filter1d

LOUD, PEAK = 16.0, 23.0  # dB over the middle
NEAR = 0.005  # s the gain needs to come down, before the moment


def course(x, rate, notes=()):
    """The mean power of the 0.1 s about each sample, and the middle one of what sounds: of all within 25 dB of the loudest
    second, which a leap cannot fill. A share of the file would not do: one who sings a third of a scene is mostly rests.
    With `notes`, `(on, off, ...)` in seconds, it is theirs, however few they are."""
    power = np.maximum(uniform_filter1d(x * x, int(0.1 * rate), mode="constant"), 0) + 1e-20
    some = power[:: rate // 100]
    sung = np.zeros(len(some), bool)
    for on, off, *_ in notes:
        sung[int(100 * on) : int(100 * off)] = True
    if sung.any():
        return power, np.median(some[sung])
    loud = np.sort(some)[-min(100, max(len(some) // 10, 1))]
    return power, np.median(some[some > loud * 10**-2.5])


def limited(x, rate, notes=()):
    """`x`, turned down where it is too loud and nowhere else."""
    x = np.nan_to_num(np.asarray(x, float), nan=0.0, posinf=0.0, neginf=0.0)
    power, middle = course(x, rate, notes)
    gain = np.minimum(1, np.sqrt(middle * 10 ** (LOUD / 10) / power))
    most = np.sqrt(middle) * 10 ** (PEAK / 20)
    gain = np.minimum(gain, most / np.maximum(np.abs(x), most))
    if gain.min() == 1:
        return x
    print(f"turned down by up to {-20 * np.log10(gain.min()):.1f} dB in {np.mean(gain < 1) * len(x) / rate:.2f} s")
    n = 2 * int(NEAR * rate) + 1
    return x * uniform_filter1d(minimum_filter1d(gain, n), n)


def told(x, rate):
    """dB over the middle of the loudest 0.1 s, and of the peak."""
    power, middle = course(x, rate)
    return 10 * np.log10(power.max() / middle), 10 * np.log10((x * x).max() / middle)


if __name__ == "__main__":
    import soundfile

    for name in sys.argv[1:]:
        x, rate = soundfile.read(name)
        x = x if x.ndim == 1 else x.mean(1)
        loud, peak = told(x, rate)
        print(f"{name}: loudest 0.1 s {loud:.1f} dB over the middle, peak {peak:.1f}{'  TOO LOUD' if loud > LOUD + 0.5 or peak > PEAK + 0.5 else ''}")
