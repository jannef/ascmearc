"""Single plucked notes: how they rise, ring out, and what partials they have; real ones and our patch's.

    pluck.py real SOUND.wav...          each a chromatic row of plucked notes, its lowest and highest named at the end of the file's name (C2B2)
    pluck.py ours PLAY PATCHES NAME OUT.wav

PLAY and PATCHES as in `proof.py`. Both print the measures' quartiles; `ours` against the real notes that `real` left in pluck.json.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

RATE = 44100
KEYS = range(36, 61)
KEPT = Path("pluck.json")
NAMES = ("rise, ms", "fall 0-0.3 s, dB", "fall 0.3-0.8 s, dB", "over 2 kHz, dB")


def level(x, wide=0.02, step=0.005):
    """dB each 5 ms, over 20 ms."""
    power = np.convolve(x**2, np.hanning(int(wide * RATE)) / (wide * RATE / 2), "same")[:: int(step * RATE)]
    return 10 * np.log10(power + 1e-12)


def of(x, key):
    """The four measures and the first eight partials' dB of a note that begins within x."""
    y = level(x)
    top = int(y[:100].argmax())
    low = np.flatnonzero(y[: top + 1] < y[top] - 20)
    begun = int(low[-1]) if len(low) else 0
    rise = 5 * int(np.flatnonzero(y[begun : top + 1] >= y[top] - 3)[0])
    at = lambda s: y[top + int(200 * s)] if top + int(200 * s) < len(y) else np.nan
    first = x[begun * 220 : begun * 220 + 2205]
    s = np.abs(np.fft.rfft(first * np.hanning(len(first)))) ** 2
    f = np.fft.rfftfreq(len(first), 1 / RATE)
    treble = 10 * np.log10(s[f > 2000].sum() / s.sum())
    body = x[(top + 10) * 220 :][: int(0.2 * RATE)]
    s = np.abs(np.fft.rfft(body * np.hanning(len(body)), 1 << 17)) ** 2
    f = np.fft.rfftfreq(1 << 17, 1 / RATE)
    root = 440 * 2 ** ((key - 69) / 12)
    # The first partial's own place first: a plucked string stands some cents off the written note.
    many = [10 * np.log10(s[(f > (n - 0.3) * root) & (f < (n + 0.3) * root)].sum() + 1e-12) for n in range(1, 9)]
    many = np.array(many) - 10 * np.log10(np.sum(10 ** (np.array(many) / 10)))
    return [rise, at(0) - at(0.3), at(0.3) - at(0.8), treble], np.maximum(many, -50).tolist()


def number(name):
    note, octave = name[:-1], int(name[-1])
    return {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}[note[0]] - note.count("b") + 12 * (octave + 1)


def onsets(x):
    """Where the level climbs 12 dB in 0.05 s to within 25 dB of the row's loudest; none nearer than 0.7 s."""
    y = level(x)
    found = []
    for t in range(10, len(y) - 10):
        if y[t : t + 10].max() > y.max() - 25 and y[t : t + 10].max() - y[t - 10 : t].max() > 12 and (not found or t - found[-1] > 140):
            found.append(t)
    return found


def sounding(x, a, b):
    """The key of a to b whose partials hold the most, less what lies between them."""
    s = np.sqrt(np.abs(np.fft.rfft(x * np.hanning(len(x)), 1 << 17)))
    at = lambda hz: s[(np.array(hz) * (1 << 17) / RATE).astype(int)]
    best = lambda key: max(np.mean(at(root * np.arange(1, 9)) - at(root * (np.arange(1, 9) - 0.5))) for root in 440 * 2 ** ((key + np.linspace(-0.4, 0.4, 17) - 69) / 12))
    return max(range(a, b + 1), key=best)


def show(rows):
    for name, v in zip(NAMES, np.array(rows, float).T):
        print(f"   {name:22}", np.nanquantile(v, [0.25, 0.5, 0.75]).round(1))


def read(path):
    rate, x = wavfile.read(path)
    x = (x[:, 0] if x.ndim > 1 else x).astype(float) / (32768 if x.dtype == np.int16 else 1)
    return x if rate == RATE else resample_poly(x, RATE // 300, rate // 300)


def main():
    what, *rest = sys.argv[1:]
    if what == "real":
        kept = []
        for path in rest:
            a, b = (number(n) for n in re.findall(r"[A-G]b?\d", Path(path).name.replace(".wav", "").split(".mono")[0].rsplit(".", 1)[-1]))
            x = read(path)
            starts = onsets(x)
            # A finger laid on the string to stop it sounds too: a note is what sounds as the next key of the row.
            row, due = [], a
            for t, end in zip(starts, [*starts[1:], len(x) // 220]):
                if due <= b and sounding(x[(t + 10) * 220 :][: int(0.4 * RATE)], a, b) == due:
                    row.append((due, t, end))
                    due += 1
            print(Path(path).name, len(row), "of", b - a + 1)
            kept += [(key, *of(x[max(t - 10, 0) * 220 : end * 220], key)) for key, t, end in row if key in KEYS]
        KEPT.write_text(json.dumps(kept))
        print(len(kept), "real notes")
        show([k[1] for k in kept])
        return
    tool, patches, name, out = rest
    notes = Path(out).with_suffix(".notes")
    notes.write_text("".join(f"{3 * k + 0.1:.2f},{3 * k + 1.6:.2f},{key},0,0\n" for k, key in enumerate(KEYS)))
    subprocess.run([tool, f"{patches}:{name}", "section", notes, out], check=True, capture_output=True)
    x = read(out)
    mine = [(key, *of(x[int((3 * k + 0.05) * RATE) : int((3 * k + 3) * RATE)], key)) for k, key in enumerate(KEYS)]
    print(len(mine), "notes of", name)
    show([m[1] for m in mine])
    real = json.loads(KEPT.read_text())
    near = lambda key: np.median([r[2] for r in real if abs(r[0] - key) <= 3], 0)
    far = lambda rows: np.median([np.abs(np.array(r[2]) - near(r[0])).mean() for r in rows])
    print(f"   partials off the real middle: a real note {far(real):.1f} dB, ours {far(mine):.1f}")
    print("   ours less the real, partial by partial:", np.median([np.array(m[2]) - near(m[0]) for m in mine], 0).round(1))


if __name__ == "__main__":
    main()
