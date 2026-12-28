"""Reading: any sound file becomes one channel at 48 kHz whose sounding stretches have one known loudness."""
import dataclasses

import numpy as np
import soundfile
from scipy.signal import butter, resample_poly, sosfiltfilt

RATE = 48000
SOUNDING = 0.1  # rms of the sounding stretches: -20 dB
db = lambda power: 10 * np.log10(np.maximum(power, 1e-15))


@dataclasses.dataclass
class Sound:
    x: np.ndarray  # one channel at RATE, brought to SOUNDING
    top: float     # Hz: nothing is above it in the file
    gain: float    # dB that were laid on
    clipped: int   # samples at the file's bound, three or more in a row


def prepared(x, rate):
    """A Sound of samples in -1..1, one column a channel; None where there is nothing to measure."""
    x = np.asarray(x, float)
    x = x[:, None] if x.ndim == 1 else x
    if not np.isfinite(x).all():
        raise ValueError("a sample that is no number")
    x = x[:, int(np.argmax((x**2).sum(0)))]  # the louder channel: a sum of both would comb the hall
    full = np.abs(x) >= 0.999
    clipped = int((full[2:] & full[1:-1] & full[:-2]).sum())
    if rate != RATE:
        step = np.gcd(rate, RATE)
        x = resample_poly(x, RATE // step, rate // step)
    n = RATE // 20
    power = (x[: len(x) // n * n].reshape(-1, n) ** 2).mean(1)
    if not len(power) or power.max() < 1e-6:  # no 50 ms over -60 dB: silence isn't scaled up
        return None
    gain = SOUNDING / np.sqrt(power[power > np.quantile(power, 0.95) * 1e-3].mean())
    return Sound(x * gain, min(rate, RATE) / 2, 20 * np.log10(gain), clipped)


def read(path, begin=0.0, end=None):
    info = soundfile.info(path)
    stop = None if end is None else int(end * info.samplerate)
    x, rate = soundfile.read(path, start=int(begin * info.samplerate), stop=stop, always_2d=True)  # soundfile knows 16, 24, 32 bits and floats
    return prepared(x, rate)


def band(x, low, high):
    return sosfiltfilt(butter(4, [low, high], "band", fs=RATE, output="sos"), x)


def course(x, wide, hop):
    """The power in windows of `wide` samples, one each `hop`, the first centred on 0."""
    total = np.cumsum(np.r_[0, x**2])
    at = np.arange(0, len(x), hop)
    a, b = np.maximum(at - wide // 2, 0), np.minimum(at + wide - wide // 2, len(x))
    return (total[b] - total[a]) / (b - a)


def usual(x):
    """The voice's usual loudness, dB beside SOUNDING, each 50 ms: the mean of what sounds in the 3 s around."""
    power = course(x, RATE // 20, RATE // 20)
    out = np.zeros(len(power))
    for k in range(len(power)):
        near = power[max(k - 30, 0) : k + 31]
        out[k] = db(near[near >= np.quantile(near, 0.9) * 0.03].mean() / SOUNDING**2)
    return out
