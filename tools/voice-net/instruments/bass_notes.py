"""A bass clarinet's single notes as lessons and as a test.

    bass_notes.py NOTES OUT        NOTES as `tones.py` writes them, before anything is kept out

The rule: a note whose key divided by four leaves three (39, 43, 47, ... 79) is kept out, at every loudness; all others are lessons.
Each note is cut in the middle of the rests about it and put into a take of its loudness, learned and kept ones apart. Where the reader wrote a note
an octave low (its odd partials 20 dB and more under the even ones), its key is put right; what it wrote under 0.3 s is no note.
"""
import csv, json, sys
from pathlib import Path
import numpy as np
R, F = 44100, 441
src, out = map(Path, sys.argv[1:3])
[(out / d).mkdir(parents=True, exist_ok=True) for d in ("sound", "curves", "scores")]
got = {}
for p in sorted((src / "scores").glob("*.json")):
    x = np.load(src / "sound" / f"{p.stem}.npy"); c = dict(np.load(src / "curves" / f"{p.stem}.npz")); c["key"] = c["key"].astype(float); full = len(c["key"])
    notes = [n[:3] for n in json.loads(p.read_text())["notes"]]; real = [n for n in notes if n[1] - n[0] >= .3]; spurious = [n for n in notes if n[1] - n[0] < .3]
    for a, b, _ in spurious: c["key"][int(100 * a) : int(100 * b)] = np.nan
    for j, (a, b, k) in enumerate(real):
        z = x[int((a + .3 * (b - a)) * R) : int((a + .8 * (b - a)) * R)][:32768].astype(float); P = np.abs(np.fft.rfft(z * np.hanning(len(z)), 131072)) ** 2; f = np.fft.rfftfreq(131072, 1 / R); f0 = 440 * 2 ** ((k - 69) / 12)
        at = lambda m: P[(f > f0 * m * .985) & (f < f0 * m * 1.015)].max()
        odd = 10 * np.log10(sum(at(m) for m in (1, 3, 5, 7)) / sum(at(m) for m in (2, 4, 6, 8)))
        i, e = (int(100 * (real[j - 1][1] + a) / 2) if j else 0), (int(100 * (b + real[j + 1][0]) / 2) if j + 1 < len(real) else full)
        i, e = max(i, int(100 * a) - 60), min(e, int(100 * b) + 80)
        key = c["key"][i:e].copy()
        inside = np.zeros(e - i, bool); inside[max(int(100 * a) - i - 5, 0) : int(100 * b) - i + 5] = True; key[~inside] = np.nan
        if odd < -20: k += 12; key += 12
        off = np.abs(key - k) > 1.5; key[off] = np.nan
        got.setdefault((p.stem[1:3], k % 4 == 3), []).append((k, x[i * F : e * F], {n: (key if n == "key" else v[i:e]) for n, v in c.items()}, a - i / 100, b - i / 100, odd < -20))
rows = []
for (mark, kept), notes in sorted(got.items()):
    notes.sort(key=lambda n: n[0]); print(mark, "kept" if kept else "learned", len(notes), "notes:", *(f"{n[0]}{'^' if n[5] else ''}" for n in notes))
    size = 6
    for g in range(-(-len(notes) // size)):
        part = notes[g::-(-len(notes) // size)]; name = f"b{mark}{'k' if kept else ''}{g}"; at = 0; score = []
        for k, s, c, a, b, _ in part: score.append([round(at / 100 + a, 3), round(at / 100 + b, 3), k]); at += len(s) // F
        np.save(out / "sound" / f"{name}.npy", np.concatenate([n[1] for n in part])); np.savez(out / "curves" / f"{name}.npz", **{q: np.concatenate([n[2][q] for n in part]) for q in part[0][2]})
        (out / "scores" / f"{name}.json").write_text(json.dumps({"id": name, "singer": "b1", "manner": "normal", "vowel": "bass_clarinet", "end": at / 100, "tuning": 0.0, "notes": score, "says": [], "loud": [], "least": 150})); rows.append([name, "b1", "bass_clarinet", name, "normal", "test" if kept else "train"])
with open(out / "split.csv", "w") as f: w = csv.writer(f, lineterminator="\n"); w.writerows([["id", "singer", "section", "group", "manner", "part"], *rows])
