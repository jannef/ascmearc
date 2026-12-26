"""How many are playing? Held notes of one line, one player against a section.

    many.py SECTION_FOLDER SOLO_FOLDER        the real ones: WAVs named by note (A3_v1.wav); told, with where each measure's halves lie

Each of the first partials is brought down to nothing and its course looked at, 200 a second:
*rise and fall* (dB, the spread of its level less the course of the note), *agreement* (whether the partials bend in pitch together: one
player's all do, many players' beat each by itself; the mean correlation of their pitches), *width* (cents, how far its power lies about its middle).
"""

import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, resample_poly, sosfiltfilt

RATE, FINE = 44100, 200
NAMES = ("rise and fall", "agreement", "width")


def of(x, key, most=8):
    """The three numbers of a held stretch of sound whose key is known to a third of a semitone or so; `x` at 44.1 kHz."""
    f0 = 440 * 2 ** ((key - 69) / 12)
    # The true middle: the best comb within 60 cents.
    n = len(x)
    power = np.abs(np.fft.rfft(x * np.hanning(n), 4 * n)) ** 2
    hertz = RATE / (4 * n)
    turns = 2 ** (np.arange(-60, 61, 2) / 1200)
    comb = [sum(np.log(power[int(h * f0 * t * (1 - 0.01) / hertz) : int(h * f0 * t * (1 + 0.01) / hertz) + 1].sum() + 1e-12) for h in range(1, 5)) for t in turns]
    f0 *= turns[int(np.argmax(comb))]
    t = np.arange(n) / RATE
    level, bend, loud, wide = [], [], [], []
    for h in range(1, most + 1):
        if h * f0 > 7000:
            break
        reach = min(0.45 * f0, 0.05 * h * f0 + 12)
        down = x * np.exp(-2j * np.pi * h * f0 * t)
        low = butter(4, reach, fs=RATE, output="sos")
        z = (sosfiltfilt(low, down.real) + 1j * sosfiltfilt(low, down.imag))[:: RATE // FINE]
        z = z[12:-12]
        db = 20 * np.log10(np.abs(z) + 1e-9)
        slow = np.polyval(np.polyfit(np.arange(len(db)), db, 2), np.arange(len(db)))
        level.append((db - slow).std())
        turn = np.angle(z[1:] * np.conj(z[:-1])) * FINE / (2 * np.pi) / (h * f0) * 1731
        weight = np.abs(z[1:]) * np.abs(z[:-1])
        bell = np.hanning(11)
        bend.append(np.convolve(turn * weight, bell, "same") / np.convolve(weight, bell, "same"))
        loud.append(np.mean(np.abs(z) ** 2))
        middle = (turn * weight).sum() / weight.sum()
        wide.append(np.sqrt((weight * (bend[-1] - middle) ** 2).sum() / weight.sum()))
    use = [k for k in range(len(level)) if 10 * np.log10(loud[k] / max(loud)) > -35]
    pairs = [np.corrcoef(bend[a], bend[b])[0, 1] for a in use for b in use if a < b]
    return np.array([np.median([level[k] for k in use]), np.mean(pairs) if pairs else np.nan, np.median([wide[k] for k in use])])


def stretches(x, key, begin=0.5, length=1.5, most=3):
    """`of` for up to `most` stretches of a note alone in a file."""
    n = int(length * RATE)
    loud = np.sqrt(np.convolve(x**2, np.ones(4410) / 4410, "same"))
    sounds = np.flatnonzero(loud > loud.max() * 0.1)
    first, last = sounds[0] + int(begin * RATE), sounds[-1] - int(0.4 * RATE)
    return [of(x[a : a + n], key) for a in range(first, last - n, n)][:most]


def key_of(name):
    note = name.split("_")[0]
    return 12 * (int(note[-1]) + 1) + {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}[note[0]] + ("s" in note)


def real(folder, up=0):
    """{file: stretches x 3}. `up`: 12 where the names count their octaves one lower."""
    out = {}
    for file in sorted(Path(folder).glob("*.wav")):
        rate, x = wavfile.read(file)
        x = x[:, 0].astype(float) / 32768
        x = resample_poly(x, RATE, rate) if rate != RATE else x
        key = key_of(file.stem) + up
        out[file.stem, key] = np.array(stretches(x, key))
    return out


def main():
    ends = {}
    for name, folder in zip(("section", "solo"), sys.argv[1:3]):
        found = real(folder, 12 if name == "section" else 0)
        for (file, key), rows in found.items():
            print(f"{name:8}{file:8}{key:4}" + "".join(f"{v:8.2f}" for v in (rows.mean(0) if len(rows) else [])) + f"  ({len(rows)})")
        whole = np.concatenate([r for (_, key), r in found.items() if len(r) and 69 <= key <= 90])
        ends[name] = np.nanquantile(whole, [0.1, 0.5, 0.9], axis=0)
        for k, what in enumerate(NAMES):
            print(f"{name:8}{what:14} tenth, middle, nine tenths " + "".join(f"{v:7.2f}" for v in ends[name][:, k]) + f"  of {len(whole)}")


if __name__ == "__main__":
    main()
