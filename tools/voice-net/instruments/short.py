"""Short separate strokes: how they rise, how long they stand, how they ring out; real ones and ours.

    short.py files FOLDER...               one stroke a file
    short.py ours NAME FOLDER...           what `section.py sing` made: its separate notes of 0.04 to 0.3 s with 0.03 s of rest behind them
"""

import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fast import level  # noqa: E402

STEP = 1000 * 110 / 44100  # ms between levels


def of(x):
    """ms from 20 dB under the peak to 3 under it, ms above 6 dB under the peak, dB a tenth of a second of the fall from 6 to 26 under it, dB between the partials' and the first 30 ms' treble."""
    y = level(x)
    # Over 20 ms: at 6 a low string's own cycles, 5 ms long, are read as the stroke's end.
    y = np.convolve(np.pad(y, 4, mode="edge"), np.hanning(11)[1:-1] / np.hanning(11).sum(), "valid")
    top = int(y.argmax())
    peak = y[top]
    before, after = y[: top + 1], y[top:]
    last = lambda v, under: int(np.flatnonzero(v < peak - under)[-1]) if (v < peak - under).any() else 0
    first = lambda v, under: int(np.flatnonzero(v < peak - under)[0]) if (v < peak - under).any() else len(v)
    begun = last(before, 20)
    rise = int(np.flatnonzero(y[begun : top + 1] >= peak - 3)[0]) * STEP
    wide = (top - last(before, 6) + first(after, 6)) * STEP
    a, b = first(after, 6), first(after, 26)
    fall = 20 / max((b - a) * STEP / 100, 0.01) if b < len(after) else np.nan
    n = 1323
    at = max((last(before, 20)) * 110, 0)
    treble = lambda p: (lambda s: 10 * np.log10(s[int(5000 * n / 44100) : int(14000 * n / 44100)].sum() / s.sum()))(np.abs(np.fft.rfft(p * np.hanning(n))) ** 2)
    early = treble(x[at : at + n]) if at + n <= len(x) else np.nan
    return rise, wide, fall, early


def show(name, rows):
    rows = np.array(rows, float)
    print(f"{name} ({len(rows)})")
    for what, v in zip(("rise, ms", "wide, ms", "fall, dB in 0.1 s", "treble of the first 30 ms, dB"), rows.T):
        print(f"   {what:32}", np.nanquantile(v, [0.1, 0.25, 0.5, 0.75, 0.9]).round(1))


def main():
    what, *rest = sys.argv[1:]
    if what == "files":
        for folder in rest:
            rows = []
            for f in sorted(Path(folder).glob("*.wav")):
                rate, x = wavfile.read(f)
                x = (x[:, 0] if x.ndim > 1 else x).astype(float) / (32768 if x.dtype == np.int16 else 2**31)
                rows.append(of(resample_poly(x, 44100, rate) if rate != 44100 else x))
            show(Path(folder).name, rows)
        return
    rows = []
    for folder in rest[1:]:
        for f in sorted(Path(folder).glob("*.curves.npz")):
            notes, x = np.load(f)["notes"], np.load(str(f).replace(".curves.npz", ".npy")).astype(float)
            for k, (on, end, _) in enumerate(notes):
                before = on - notes[k - 1][1] if k else 1
                behind = notes[k + 1][0] - end if k + 1 < len(notes) else 1
                if 0.04 <= end - on <= 0.3 and before > 0.03 and behind > 0.03:
                    rows.append(of(x[int((on - min(before, 0.05)) * 44100) : int((end + min(behind, 0.6)) * 44100)]))
    show(rest[0], rows)


if __name__ == "__main__":
    main()
