"""Fast notes and repeated strokes: how true, how deep the dips; real players' and ours.

    fast.py real SHARED TREMOLO_FOLDER...        the learned violin takes' own fast notes; held notes played tremolo
    fast.py ours SHARED FOLDER...                what `section.py sing` made: asked by the performer, and in the finished sound
"""

import json
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent))
from near import measure  # noqa: E402

BRIEF = 0.13


def level(x, size=256, hop=110):
    """dB, 400 a second, windows of 6 ms: fast enough for a bow that turns twelve times a second."""
    n = (len(x) - size) // hop
    at = np.arange(n)[:, None] * hop + np.arange(size)
    return 10 * np.log10((x[at] * np.hanning(size)) ** 2 @ np.ones(size) + 1e-12)


def true(key, notes):
    """Cents off of each brief note's middle, from pitch curves of 100 a second."""
    out = []
    for on, off, k in notes:
        if off - on < BRIEF:
            a, b = int(round((on + 0.35 * (off - on)) * 100)), int(round((on + 0.8 * (off - on)) * 100)) + 1
            out.append(np.nanmedian(key[a:b]) - k if np.isfinite(key[a:b]).any() else np.nan)
    return np.array(out) * 100


def strokes(x):
    """A tremolo's turns of the bow: (how many a second, the middle depth of the dips between them in dB, how uneven the strokes' peaks are in dB)."""
    y = level(x)
    y = y[y > y.max() - 30]
    y = np.convolve(y, np.hanning(9) / np.hanning(9).sum(), "valid")
    slow = np.convolve(np.pad(y, 100, mode="edge"), np.hanning(201) / np.hanning(201).sum(), "valid")
    y = y - slow
    power = np.abs(np.fft.rfft(y * np.hanning(len(y)))) ** 2
    f = np.fft.rfftfreq(len(y), 110 / 44100)
    use = (f > 6) & (f < 32)
    rate = f[use][np.argmax(power[use])]
    step = 400.9 / rate
    ends = np.arange(0, len(y) - step, step)
    top = np.array([y[int(e) : int(e + step)].max() for e in ends])
    low = np.array([y[int(e) : int(e + step)].min() for e in ends])
    return rate, float(np.median(top - low)), float(np.std(top))


def dips(y, notes):
    """The dip of the level between each two brief notes that touch: (on one pitch, on two)."""
    out = {"joined": [], "again": []}
    for (a0, b0, k0), (a, b, k) in zip(notes, notes[1:]):
        if a - a0 < BRIEF and b - a < BRIEF and a - b0 < 0.02:
            i, j, m = (int(v * 400.9) for v in (a0, b, a))
            if j < len(y) and m - i > 8:
                out["again" if k == k0 else "joined"].append(min(y[i:m].max(), y[m:j].max()) - y[max(m - 12, i) : m + 12].min())
    return out


def ours(folders):
    import takes

    for folder in folders:
        rows, dip = [], {"joined": [], "again": []}
        for file in sorted(Path(folder).glob("*.curves.npz")):
            data = np.load(file)
            x, notes = np.load(str(file).replace(".curves.npz", ".npy")).astype(float), data["notes"]
            pitch, _ = takes.pitch(x, measure.level_and_bright(x)[0], "violin")
            rows.append((true(data["x"][:, 0], notes), true(pitch, notes)))
            for k, v in dips(level(x), notes).items():
                dip[k] += v
        for name, off in zip(("asked", "played"), (np.concatenate(r) for r in zip(*rows))):
            print(f"{Path(folder).name:20}{name:8}{len(off)} notes: within 50 cents {np.mean(abs(off) < 50):.0%}, within 100 {np.mean(abs(off) < 100):.0%}, not heard {np.isnan(off).mean():.0%}")
        for k, v in dip.items():
            print(f"{Path(folder).name:20}dip, {k}:", np.quantile(v, [0.1, 0.5, 0.9]).round(1) if v else "none", len(v), f"within 2.0 to 9.2: {np.mean([2 <= d <= 9.2 for d in v]) if v else 0:.0%}")


def main():
    if sys.argv[1] == "ours":
        return ours(sys.argv[3:])
    shared = Path(sys.argv[2])
    off, dip = [], {"joined": [], "again": []}
    for file in sorted((shared / "scores").glob("[ke][rs]*.json")):
        score = json.loads(file.read_text())
        key = np.load(shared / "curves" / f"{file.stem}.npz")["key"] - score["tuning"]
        off.append(true(key, score["notes"]))
        y = level(np.load(shared / "sound" / f"{file.stem}.npy").astype(float))
        for k, v in dips(y, score["notes"]).items():
            dip[k] += v
    off = np.concatenate(off)
    print(f"{len(off)} notes under {BRIEF} s: within 50 cents {np.mean(abs(off) < 50):.0%}, within 100 {np.mean(abs(off) < 100):.0%}, not heard {np.isnan(off).mean():.0%}")
    for name, v in dip.items():
        print(f"dip between two fast notes, {name}: tenth, middle, nine tenths", np.quantile(v, [0.1, 0.5, 0.9]).round(1) if v else "none", len(v))
    for folder in sys.argv[3:]:
        rows = []
        for f in sorted(Path(folder).glob("*.wav")):
            rate, x = wavfile.read(f)
            x = (x[:, 0] if x.ndim > 1 else x).astype(float) / 32768
            rows.append(strokes(resample_poly(x, 44100, rate) if rate != 44100 else x))
        rows = np.array(rows)
        for k, what in enumerate(("turns a second", "depth, dB", "peaks uneven by, dB")):
            print(f"{Path(folder).name:28}{what:22}", np.quantile(rows[:, k], [0.1, 0.5, 0.9]).round(1), len(rows))


if __name__ == "__main__":
    main()
