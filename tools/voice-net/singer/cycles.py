"""At changes of note in men's low takes: how unlike each cycle is to the next, in the recordings and in two voices (README.md, "What men lack at changes of note").

    cycles.py OLD.pt OLD_SHARED NEW.pt SHARED RECORDINGS TAKES
"""
import csv, json, sys, numpy as np, torch, soundfile
from pathlib import Path
import round_judge as J, hybrid
from sing import SAID, on_frames, place
old, old_shared, new, shared, recordings, most = sys.argv[1:]; shared = Path(shared); vowels = dict(zip("aeiou", SAID)); AFTER = [.05, .08, .12, .17, .25, .4]; W = .08
def changes(i):
    k = np.load(shared / "curves" / f"{i}.npz")["key"].astype(float); n = json.loads((shared / "scores" / f"{i}.json").read_text())["notes"]
    for (a, b, p, *_), (c, d, q, *_) in zip(n, n[1:]):
        if abs(p - q) < 2 or q > 57 or min(b - a, d - c) < .3 or c - b > .03: continue
        x, y, z = k[int(100 * c) + 15 : int(100 * d) - 5], k[int(100 * b) - 15 : int(100 * b) - 5], k[int(100 * c) - 8 : int(100 * c) + 25]
        if np.isnan(x).all() or np.isnan(y).all(): continue
        now, was = np.nanmedian(x), np.nanmedian(y); there = np.flatnonzero(abs(z - now) < .5)
        if len(there): yield int(100 * c) - 8 + there[0], was, int(100 * d), k
from scipy.signal import butter, sosfiltfilt, resample_poly
OFF = np.arange(-.14, .24, .02); BANDS = [(200, 700), (700, 1200), (1200, 3000)]
def read(x, r, jobs):
    """How unlike a cycle is to the next: 10 log10 (1 - r) / r at the lag within 12 % of the told period where r is greatest, over two cycles; and the pitch at that lag less the told one, semitones."""
    out = []; ys = [sosfiltfilt(butter(4, e, "bandpass", fs=r, output="sos"), x) for e in BANDS]
    for t, was, end, k in jobs:
        row = []
        for s in OFF:
            m = t / 100 + s; q = np.interp(100 * m, np.arange(len(k)), k)
            if np.isnan(q) or m > end / 100 - .03: row.append([np.nan] * 4); continue
            p = r / (440 * 2 ** ((q - 69) / 12)); n = int(p); i = int(m * r); lags = np.arange(int(.88 * p), int(1.12 * p) + 2); one = []
            for y in ys:
                a = i - n - lags // 2
                if a.min() < 0 or i + 3 * n > len(y): one.append((np.nan, np.nan)); continue
                c = [np.dot(u := y[b : b + 2 * n], v := y[b + l : b + l + 2 * n]) / np.sqrt(np.dot(u, u) * np.dot(v, v) + 1e-20) for b, l in zip(a, lags)]
                j = int(np.argmax(c)); one.append((c[j], lags[j]))
            row.append([10 * np.log10((1 - c + 1e-6) / max(c, .02)) for c, _ in one] + [12 * np.log2(p / one[0][1])])
        out.append(row)
    return np.array(out, float).reshape(-1, len(OFF), 4)
rows = [r for r in csv.DictReader(open(shared / "split.csv")) if r["part"] in ("val", "train") and r["singer"][0] == "m" and r["vowel"] in vowels and (shared / "curves" / f"{r['id']}.npz").exists() and (shared / "scores" / f"{r['id']}.json").exists()]
rows = [(r, list(changes(r["id"]))) for r in rows]; rows = [q for q in rows if q[1]]; dice = np.random.default_rng(1); rows = [rows[i] for i in sorted(dice.permutation(len(rows))[: int(most)])]
V = [("today", *J.opened(old, False), Path(old_shared)), ("new", *J.opened(new, True), shared)]; got = {k: [] for k in ("real", "today", "new")}; who = []
for n, (r, jobs) in enumerate(rows):
    x, rate = soundfile.read(Path(recordings) / r["file"], always_2d=True); got["real"].append(read(x.mean(1), rate, jobs)); who += [r["singer"]] * len(jobs)
    for name, v, singers, of in V:
        c = dict(np.load(of / "curves" / f"{r['id']}.npz")); torch.manual_seed(n)
        with torch.no_grad(): y = v(*on_frames(c, (vowels[r["vowel"]], []), len(c["key"]) / 100), place(r["singer"], singers))[0]
        got[name].append(read(y.numpy(), hybrid.RATE, jobs))
g = {k: np.concatenate(v) for k, v in got.items()}; ok = np.all([np.isfinite(v).all(2) for v in g.values()], 0); print(len(rows), "takes,", len(who), "changes")
print("ms from the new note's being reached:", (1000 * OFF).round().astype(int))
for j, e in enumerate([*BANDS, "pitch off the told, middle of the size"]):
    for k, v in g.items(): print(e, f"{k:6s}", np.array([np.median((abs(v[..., 3]) if j == 3 else v[..., j])[ok[:, s], s]) for s in range(len(OFF))]).round(2 if j == 3 else 1))
