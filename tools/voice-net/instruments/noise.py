"""Bow and reed noise laid on our dry sounds: broad, and growing more slowly than the tone.

    noise.py fit SHARED OUT.json INSTRUMENT PLAYER ID...    the bands (dB under the whole sound at the middle loudness) by height, and
                                                            the slope, from these takes' held notes; run once a player, OUT holds all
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
HEIGHTS = [61, 67, 73, 79, 85]  # keys: each table is of the notes within three of it, the last of all above too


def held(x, notes, key):
    """For each held note: its loudness, its key, and the noise between its partials in each band under the whole, dB."""
    out = []
    window, f = np.hanning(WINDOW), np.fft.rfftfreq(WINDOW, 1 / measure.RATE)
    level, _ = measure.level_and_bright(x)
    bands = [(f >= a) & (f < b) for a, b in zip(EDGES, EDGES[1:])]
    for on, off, notes_key in notes:
        noise, whole, loud = np.zeros(len(bands)), 0.0, []
        for t in range(int(on) + 15, int(off) - 8, 2):
            c = t * measure.HOP
            near_by = key[max(t - 5, 0) : t + 6]
            if c < WINDOW // 2 or c + WINDOW // 2 > len(x) or not np.isfinite(near_by).all() or np.ptp(near_by) > 0.12:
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
        if len(loud) >= 4:
            out.append([np.mean(loud), notes_key, *10 * np.log10(noise / whole + 1e-12)])
    return np.array(out).reshape(-1, len(bands) + 2)


def fit(shared, path, instrument, player, ids):
    found = []
    for take in ids:
        score = json.loads((shared / "scores" / f"{take}.json").read_text())
        key = np.load(shared / "curves" / f"{take}.npz")["key"].astype(float)
        found.append(held(np.load(shared / "sound" / f"{take}.npy").astype(float), [[100 * a, 100 * b, k] for a, b, k in score["notes"]], key))
    v = np.concatenate(found)
    loud, key, noise = v[:, 0] - np.median(v[:, 0]), v[:, 1], v[:, 2:]
    zone = np.clip(np.round((key - HEIGHTS[0]) / 6), 0, len(HEIGHTS) - 1).astype(int)
    # Straight lines through all heights together: one slope, a middle for each height.
    slopes, middle = [], np.full((len(HEIGHTS), noise.shape[1]), np.nan)
    enough = [z for z in range(len(HEIGHTS)) if (zone == z).sum() >= 8]
    for j, y in enumerate(noise.T):
        ok = np.isfinite(y) & np.isin(zone, enough)
        a = np.column_stack([loud[ok], *(zone[ok] == z for z in enough)]).astype(float)
        fitted = np.linalg.lstsq(a, y[ok], rcond=None)[0]
        slopes.append(1 + fitted[0])
        middle[enough, j] = np.where([(ok & (zone == z)).sum() >= 8 for z in enough], fitted[1:], np.nan)
    for y in middle.T:  # a height without notes, or a band without gaps, is as its neighbour
        ok = np.flatnonzero(np.isfinite(y))
        y[:] = np.interp(np.arange(len(y)), ok, y[ok])
    path = Path(path)
    all_ = json.loads(path.read_text()) if path.exists() else {}
    all_.setdefault(instrument, {})[player] = {"notes": len(v), "bands": middle.tolist(), "slope": float(np.mean(slopes))}
    path.write_text(json.dumps(all_, indent=1))
    print(instrument, player, len(v), "notes, slopes", np.round(slopes, 2))
    for h, row in zip(HEIGHTS, middle):
        print("  key", h, np.round(row, 1))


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
    bands = np.asarray(bands, float)
    keys = np.interp(np.arange(len(level)), [n[0] for n in notes], [n[2] for n in notes])
    keys = np.convolve(np.pad(keys, 3, mode="edge"), np.ones(7) / 7, "valid")
    power = 10 * np.log10(usual(x, level, middle))
    centre = np.log(np.sqrt(np.array(EDGES[1:]) * EDGES[:-1]))
    f = np.linspace(0, measure.RATE / 2, 1025)
    at = np.log(np.maximum(f, 20))
    # The bands overlap so that their powers add to one (each its own noise), and end flat; under 200 Hz the noise falls by 12 dB an octave.
    fall = -12 * np.maximum(np.log2(200 / np.maximum(f, 20)), 0)
    shapes = [np.sqrt(np.interp(at, centre, row)) * 10 ** (fall / 20) for row in np.eye(len(centre))]
    # What each lays into each band, of white of height 1; then as much of each as makes the bands what the table says.
    into = np.array([[2 * (s[(f >= a) & (f < b)] ** 2).sum() / 2 / (len(f) - 1) for s in shapes] for a, b in zip(EDGES, EDGES[1:])])
    asked = 10 ** (bands / 10)
    gains = asked / into.sum(1)
    for _ in range(200):
        gains *= (asked / (gains @ into.T)) ** 0.5
    gains = 10 * np.log10(gains)
    dice = np.random.default_rng(seed)
    out, t = x.copy(), np.arange(len(x)) / measure.HOP
    for j, shape in enumerate(shapes):
        noise = fftconvolve(dice.standard_normal(len(x)), firwin2(2049, f / f[-1], shape), "same")
        out += noise * 10 ** (np.interp(t, np.arange(len(level)), np.interp(keys, HEIGHTS, gains[:, j]) + power + smooth) / 20)
    return out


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
    print("bands", np.round(bands, 1).tolist(), f"slope {slope:.2f}")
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
