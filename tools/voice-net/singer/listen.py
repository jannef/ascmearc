"""Sound files for listening: 48 kHz, 24 bits, one loudness (-22 LUFS, ITU-R BS.1770), short fades.

    python listen.py IN.wav OUT.wav [FROM TO]
"""
import sys

import numpy as np
import scipy.signal as signal
import soundfile

from limit import limited

RATE = 48000


def loudness(x):
    """Integrated, with both gates; the K filter's coefficients are the standard's for 48 kHz."""
    y = signal.lfilter([1.53512485958697, -2.69169618940638, 1.19839281085285], [1, -1.69065929318241, 0.73248077421585], x)
    y = signal.lfilter([1, -2, 1], [1, -1.99004745483398, 0.99007225036621], y)
    size, hop = int(0.4 * RATE), int(0.1 * RATE)
    power = np.array([np.mean(y[k : k + size] ** 2) for k in range(0, max(1, len(y) - size + 1), hop)])
    level = lambda p: -0.691 + 10 * np.log10(p + 1e-12)
    power = power[level(power) > -70]
    return level(power[level(power) > level(power.mean()) - 10].mean())


def ready(x, rate, target=-22.0):
    x = np.asarray(x, float)
    if rate != RATE:
        x = signal.resample_poly(x, RATE // 300, rate // 300)
    x = limited(x, RATE)
    x = x * 10 ** ((target - loudness(x)) / 20)
    ramp = np.linspace(0, 1, int(0.01 * RATE))
    x[: len(ramp)] *= ramp
    x[-len(ramp) :] *= ramp[::-1]
    most = np.abs(x).max()
    if most > 0.99:
        print(f"peak {20 * np.log10(most):.1f} dB: turned down, no longer {target} LUFS")
        x *= 0.99 / most
    return x


def main(source, out, start=None, end=None):
    x, rate = soundfile.read(source)
    if start is not None:
        x = x[int(float(start) * rate) : int(float(end) * rate)]
    soundfile.write(out, ready(x, rate), RATE, subtype="PCM_24")


if __name__ == "__main__":
    main(*sys.argv[1:])
