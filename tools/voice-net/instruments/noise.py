"""Bow and reed noise laid on our dry sounds: broad, and growing more slowly than the tone.

    noise.py fit SHARED OUT.json INSTRUMENT PLAYER ID...    the bands (dB under the whole sound at the middle loudness) and the slope,
                                                            from these takes' held notes; run once a player, OUT holds all
    noise.py add PROOF_OUT FIT.json INSTRUMENT SHARED            every breath's a and b with noise, as sides `a+n` and `b+n` for hear.py
"""

import json
import sys
from pathlib import Path

import numpy as np
from scipy.signal import fftconvolve, firwin2

sys.path.insert(0, str(Path(__file__).resolve().parent))
import near  # noqa: E402, F401
import measure  # noqa: E402

EDGES = [200, 600, 1200, 2000, 3000, 4500, 6000, 9000, 13000]
WINDOW = 4096


def held(x, notes, key):
    """For each held note: its loudness, and the noise between its partials in each band under the whole, dB."""
    out = []
    window, f = np.hanning(WINDOW), np.fft.rfftfreq(WINDOW, 1 / measure.RATE)
    level, _ = measure.level_and_bright(x)
    bands = [(f >= a) & (f < b) for a, b in zip(EDGES, EDGES[1:])]
    for on, off, _ in notes:
        noise, whole, loud = np.zeros(len(bands)), 0.0, []
        for t in range(int(on) + 15, int(off) - 8, 2):
            c = t * measure.HOP
            near_by = key[max(t - 5, 0) : t + 6]
            if c < WINDOW // 2 or c + WINDOW // 2 > len(x) or not np.isfinite(near_by).all() or np.ptp(near_by) > 0.35:
                continue
            hertz = 440 * 2 ** ((key[t] - 69) / 12)
            if hertz < 190:
                continue  # the partials' own skirts meet
            power = np.abs(np.fft.rfft(x[c - WINDOW // 2 : c + WINDOW // 2] * window)) ** 2
            turn = (f / hertz) % 1
            skirt = np.minimum(np.maximum(5 * measure.RATE / WINDOW, 0.02 * f) / hertz, 0.5)
            gap = (turn > skirt) & (turn < 1 - skirt)
            for j, w in enumerate(bands):
                noise[j] += power[w & gap].mean() * w.sum() if (w & gap).sum() >= 4 else np.nan
            whole += power[(f > 60) & (f < 13000)].sum()
            loud.append(level[t])
        if len(loud) >= 8:
            out.append([np.mean(loud), *10 * np.log10(noise / whole + 1e-12)])
    return np.array(out).reshape(-1, len(bands) + 1)


def fit(shared, path, instrument, player, ids):
    found = []
    for take in ids:
        score = json.loads((shared / "scores" / f"{take}.json").read_text())
        key = np.load(shared / "curves" / f"{take}.npz")["key"].astype(float)
        found.append(held(np.load(shared / "sound" / f"{take}.npy").astype(float), [[100 * a, 100 * b, k] for a, b, k in score["notes"]], key))
    v = np.concatenate(found)
    loud, noise = v[:, 0] - np.median(v[:, 0]), v[:, 1:]
    slopes, middle = [], []
    for y in noise.T:
        ok = np.isfinite(y)
        slope, at = np.polyfit(loud[ok], y[ok], 1)
        slopes.append(1 + slope)
        middle.append(at)
    path = Path(path)
    all_ = json.loads(path.read_text()) if path.exists() else {}
    all_.setdefault(instrument, {})[player] = {"notes": len(v), "bands": middle, "slope": float(np.mean(slopes))}
    path.write_text(json.dumps(all_, indent=1))
    print(instrument, player, len(v), "notes, bands", np.round(middle, 1), "slopes", np.round(slopes, 2))


def lay(x, notes, bands, slope, seed=1):
    """The sound and its noise, which follows the sound's loudness from 20 dB under the middle on by `slope`, under that dB for dB."""
    level, _ = measure.level_and_bright(x)
    on = np.zeros(len(level), bool)
    for a, b, _ in notes:
        on[int(a) : int(b)] = True
    middle = np.median(level[on])
    over = level - middle
    asked = np.where(over > -20, slope * over, over + 20 * (1 - slope))
    smooth = np.convolve(np.pad(asked, 3, mode="edge"), np.ones(7) / 7, "valid")
    centre = np.sqrt(np.array(EDGES[1:]) * EDGES[:-1])
    density = np.array(bands) - 10 * np.log10(np.diff(EDGES))
    f = np.linspace(0, measure.RATE / 2, 513)
    shape = np.interp(np.log(np.maximum(f, 20)), np.log(centre), density) - 12 * np.maximum(np.log2(200 / np.maximum(f, 20)), 0)
    white = np.random.default_rng(seed).standard_normal(len(x))
    noise = fftconvolve(white, firwin2(1025, f / f[-1], 10 ** ((shape - shape.max()) / 20)), "same")
    # As loud in each of the bands, together, as asked.
    power = np.abs(np.fft.rfft(noise)) ** 2
    hertz = np.fft.rfftfreq(len(noise), 1 / measure.RATE)
    now = 10 * np.log10(power[(hertz > EDGES[0]) & (hertz < EDGES[-1])].sum() * 2 / len(noise) ** 2)
    want = 10 * np.log10((10 ** (np.array(bands) / 10)).sum()) + 10 * np.log10(usual(x, level, middle))
    gain = np.interp(np.arange(len(x)) / measure.HOP, np.arange(len(level)), smooth)
    return x + noise * 10 ** ((want - now + gain) / 20)


def usual(x, level, middle):
    """The mean square of the sound where it is as loud as its middle."""
    n = measure.HOP
    square = (x[: len(x) // n * n].reshape(-1, n) ** 2).mean(1)[: len(level)]
    return np.median(square[np.abs(level[: len(square)] - middle) < 1.5])


def of(path, instrument):
    """One table for the instrument: the mean over its players."""
    each = json.loads(Path(path).read_text())[instrument].values()
    return np.mean([p["bands"] for p in each], 0), float(np.mean([p["slope"] for p in each]))


def add(out, path, instrument, shared):
    import proof

    bands, slope = of(path, instrument)
    print("bands", np.round(bands, 1), f"slope {slope:.2f}")
    for d in json.loads((out / "result.json").read_text()):
        take, k = d["id"].split("#")
        parts, notes = proof.breaths(json.loads((shared / "scores" / f"{take}.json").read_text()))
        part = parts[int(k)]
        first = max(notes[part[0]][0] - proof.LEAD, 0)
        mine = [[a - first, b - first, key] for a, b, key in (notes[j] for j in part)]
        for side in ("a", "b"):
            x = measure.read(out / f"{take}_{k}.{side}.wav").astype(float)
            proof.write(out / f"{take}_{k}.{side}+n.wav", lay(x, mine, bands, slope, seed=int(k) + 1))


if __name__ == "__main__":
    if sys.argv[1] == "fit":
        fit(Path(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5], sys.argv[6:])
    else:
        add(Path(sys.argv[2]), sys.argv[3], sys.argv[4], Path(sys.argv[5]))
