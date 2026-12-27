"""How a tongue-tip r beats: how many gaps, how fast, how deep, how wide.

    beats.py SUNG.wav...      each r of ours, by the times in SUNG.json

A gap is a dip of 300 to 3500 Hz, 12 ms at a time, at least 3 dB under the lower of the two tops within 55 ms.
Held against 16 singers alone: `ipa.toml`, "r's beats". Do not take an r's place from `align.py`: in a held vowel it was
wrong by 0.8 s, two nets alike, so their agreeing proves nothing there.
"""

import json
import sys

import numpy as np
import soundfile
from scipy.signal import butter, sosfiltfilt

HOP = 0.002


def loudness(x, rate, band=(300, 3500)):
    """dB, 500 times a second."""
    window = np.hanning(int(0.012 * rate) | 1)
    y = sosfiltfilt(butter(4, band, "bandpass", fs=rate, output="sos"), x)
    return 10 * np.log10(np.convolve(y * y, window / window.sum(), "same")[:: int(HOP * rate)] + 1e-12)


def gaps(e, start, end, least=3.0, far=0.055):
    """`(second, dB deep, seconds wide at half of that)` of each dip of `e` between two seconds."""
    k, found = int(far / HOP), []
    for i in range(max(int(start / HOP), k), min(int(end / HOP), len(e) - k)):
        if e[i] > e[i - 3 : i + 4].min():
            continue
        left, right = e[i - k : i], e[i + 1 : i + 1 + k]
        deeper = np.nonzero(left < e[i])[0], np.nonzero(right < e[i])[0]
        left = left[deeper[0][-1] + 1 if len(deeper[0]) else 0 :]
        right = right[: deeper[1][0] if len(deeper[1]) else k]
        deep = min(left.max(initial=-200), right.max(initial=-200)) - e[i]
        if deep < least or found and i * HOP - found[-1][0] <= 0.012:
            continue
        a = b = i
        while e[a] < e[i] + deep / 2:
            a -= 1
        while e[b] < e[i] + deep / 2:
            b += 1
        found.append((i * HOP, float(deep), (b - a) * HOP))
    return found


def roll(found, most=0.075):
    """The longest run of gaps not farther apart than `most` seconds."""
    best, run = [], []
    for gap in found:
        run = run + [gap] if run and gap[0] - run[-1][0] <= most else [gap]
        best = max(best, run, key=lambda r: (len(r), sum(g[1] for g in r)))
    return best


if __name__ == "__main__":
    for file in sys.argv[1:]:
        x, rate = soundfile.read(file)
        e = loudness(x, rate)
        for breath in json.load(open(file[:-4] + ".json")):
            for sign, start, end in breath["consonants"]:
                if sign[0] in "rɾ":
                    r = roll(gaps(e, start - 0.03, end + 0.03))
                    fast = f", {(len(r) - 1) / (r[-1][0] - r[0][0]):.0f} a second" if len(r) > 1 else ""
                    size = f", {np.mean([g[1] for g in r]):.0f} dB, {1000 * np.mean([g[2] for g in r]):.0f} ms wide" if r else ""
                    print(f"{file} {start:.2f} {sign}: {len(r)}{size}{fast}")
