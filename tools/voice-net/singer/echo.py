"""How much of a recording's noise between the partials a room's echo can be, by the judge's ruler. Made-up low voices of `rulers.py` with an echo, and how recordings die away beside them.

    python echo.py SHARED RECORDINGS [--takes 3]

An echo is noise that dies away by 60 dB in so many seconds, begins 5 ms after the voice, and is so many dB under it in all. `dies away`: the level 0.1, 0.2, and
0.3 s after a breath's last note, dB under the note; the echo that fits the recordings is the one whose voice dies away as they do (a singer's own release is in theirs too, so theirs is a bound).
"""
import argparse
import csv
import json
import tempfile
import warnings
from pathlib import Path

import numpy as np
import soundfile

import rulers
from rulers import BANDS, HOP, RATE, scratch

ROOMS = {"none": None, "0.3 s, -20 dB": (0.3, 20), "0.3 s, -12 dB": (0.3, 12), "0.5 s, -20 dB": (0.5, 20), "0.5 s, -12 dB": (0.5, 12), "0.5 s, -6 dB": (0.5, 6)}


def room(x, of):
    if of is None:
        return x
    long, down = of
    t = np.arange(int(long * RATE)) / RATE
    tail = np.random.default_rng(1).standard_normal(len(t)) * 10 ** (-3 * t / long) * (t > 0.005)
    tail *= 10 ** (-down / 20) / np.sqrt((tail**2).sum())
    n = len(x) + len(tail)
    return x + np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(tail, n), n)[: len(x)]


def dying(x, ok):
    """dB under the last 0.1 s of each breath, 0.1, 0.2, and 0.3 s after its end."""
    level = lambda a, b: 10 * np.log10(np.mean(x[int(a * RATE) : int(b * RATE)] ** 2) + 1e-14)
    out = []
    for k in np.flatnonzero(ok[:-1] & ~ok[1:]) + 1:
        if k > 40 and ok[k - 30 : k].all() and k + 36 < len(ok) and not ok[k : k + 36].any():
            out.append([level(k / 100 + s - 0.02, k / 100 + s + 0.02) - level(k / 100 - 0.15, k / 100 - 0.05) for s in (0.1, 0.2, 0.3)])
    return out


def main():
    p = argparse.ArgumentParser()
    p.add_argument("shared", type=Path)
    p.add_argument("recordings", type=Path)
    p.add_argument("--takes", type=int, default=3)
    a = p.parse_args()
    rows = []
    for r in csv.DictReader(open(a.shared / "split.csv")):
        file, score = a.shared / "curves" / f"{r['id']}.npz", a.shared / "scores" / f"{r['id']}.json"
        if r["part"] == "train" and r["singer"][0] == "m" and file.exists() and score.exists():
            key = float(np.nanmedian(np.load(file)["key"]))
            if 40 <= key <= 52:
                rows.append((key, r["id"], r, score))
    rows.sort(key=lambda r: r[:2])
    real = {}
    for _, i, r, _ in rows[:: max(1, len(rows) // 80)]:
        x = soundfile.read(a.recordings / r["file"], always_2d=True)[0].mean(1)
        real.setdefault(r["singer"], []).extend(dying(x, ~np.isnan(np.load(a.shared / "curves" / f"{i}.npz")["key"])))
    each = np.array([np.median(v, 0) for v in real.values() if len(v) > 2])
    print(f"recordings of {len(each)} men die away: 0.1, 0.2, 0.3 s after the end {np.median(each, 0).round(1)} dB; the driest {each.min(0).round(1)}, the wettest {each.max(0).round(1)}")
    got, fades = {}, {}
    with tempfile.TemporaryDirectory() as folder:
        for middle, i, r, score in rows[:: max(1, len(rows) // a.takes)][: a.takes]:
            c = np.load(a.shared / "curves" / f"{i}.npz")
            key, level = c["key"].astype(float)[:1000], c["level"].astype(float)[:1000]
            ok = ~np.isnan(key)
            notes = [[100 * n[0], 100 * n[1], n[2]] for n in json.loads(score.read_text())["notes"] if 100 * n[1] < len(key)]
            t = np.arange((len(key) + 50) * HOP) / RATE * 100
            straight = np.interp(np.arange(len(key)), np.flatnonzero(ok), key[ok])
            f0 = 440 * 2 ** ((np.interp(t, np.arange(len(key)), straight) - 69) / 12)
            full = np.where(ok & ~np.isnan(level), level - np.nanpercentile(level[ok], 95), -80)
            loud = 10 ** (np.interp(t, np.arange(len(key)), full, right=-80) / 20)
            tone, parts = rulers.sound(f0, loud)
            power = lambda x, b: (np.abs(np.fft.rfft(x)) ** 2)[slice(*(np.array(BANDS[b]) * len(x) / RATE).astype(int))].sum()
            noise = sum(q * np.sqrt(power(tone, b) / power(q, b)) for b, q in enumerate(parts))
            for name, of in ROOMS.items():
                for down in (12, 20, 30):
                    path = f"{folder}/x.wav"
                    x = room(tone + 10 ** (-down / 20) * noise, of)
                    soundfile.write(path, x, RATE, subtype="FLOAT")
                    g = scratch.scratch(path, notes)
                    got.setdefault((name, down), []).append([[g[f"{q}-{w}"][0] for q, w in BANDS], g["held"][:3], g["change"][:3]])
                    if down == 20:
                        fades.setdefault(name, []).extend(dying(x, np.append(ok, np.zeros(50, bool))))
    print("dB the ruler reads more with an echo, in three bands, the noise 12, 20, 30 dB under the tone")
    for name in ROOMS:
        if ROOMS[name] is None:
            continue
        d = [np.nanmedian(np.array(got[name, down]) - np.array(got["none", down]), 0).round(1) for down in (12, 20, 30)]
        print(f"{name:14} dies away {np.median(fades[name], 0).round(1) if fades.get(name) else '-'}")
        for k, part in enumerate(("all", "held", "changes")):
            print(f"   {part:8}", "; ".join(" ".join(f"{v:5.1f}" for v in q[k]) for q in d))


if __name__ == "__main__":
    warnings.filterwarnings("ignore")
    main()
