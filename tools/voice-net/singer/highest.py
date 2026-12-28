"""Notes over F sharp 5: how far each of two voices is from the recordings there, each told brightness as SHARED counts it (today's performer's way).

    highest.py TODAY.pt NEW.pt SHARED RECORDINGS [DRAWS]

With --women on women's takes alone. Every take of `train` and `val` (`test` only with SEALED=1) with 0.3 s over it in one piece; from each such piece, with 0.1 s to either side, the distance of the lessons, the mean over DRAWS (4) sets of draws. A take
counts once, by the mean of its pieces. The bar: the middle over takes no farther than today's voice, on all takes. `val` alone is told too, and decides nothing: it has few.
"""
import csv
import os
import sys
from pathlib import Path

import numpy as np
import soundfile
import torch

import hybrid
import round_judge
from sing import SAID, on_frames, place

women = "--women" in sys.argv
today, new, shared, recordings, *draws = (a for a in sys.argv[1:] if a != "--women")
shared, draws, vowels = Path(shared), int((draws or [4])[0]), dict(zip("aeiou", SAID))

PARTS = ("test",) if os.environ.get("SEALED") else ("train", "val")  # by hand, once


def pieces(key):
    high = np.r_[False, np.nan_to_num(key) > 78.5, False]
    turns = np.flatnonzero(high[1:] != high[:-1]).reshape(-1, 2)
    return [(max(a - 10, 0) / 100, (b + 10) / 100) for a, b in turns if b - a >= 30]


rows = []
for r in csv.DictReader(open(shared / "split.csv")):
    f = shared / "curves" / f"{r['id']}.npz"
    if r["part"] in PARTS and (r["singer"][0] == "f" or not women) and r["vowel"] in vowels and f.exists() and (own := pieces(np.load(f)["key"])):
        rows.append((r, own))
if len(rows) > 60:  # all of `val`, and training takes evenly
    val, train = ([q for q in rows if q[0]["part"] == part] for part in ("val", "train"))
    rows = val + train[:: -(-len(train) // max(60 - len(val), 1))]
voices, far = [round_judge.opened(p, k == 1) for k, p in enumerate((today, new))], np.zeros((len(rows), 2))
for n, (r, own) in enumerate(rows):
    c = dict(np.load(shared / "curves" / f"{r['id']}.npz"))
    x = torch.tensor(soundfile.read(Path(recordings) / r["file"], always_2d=True)[0].mean(1), dtype=torch.float32)
    given = on_frames(c, (vowels[r["vowel"]], []), len(c["key"]) / 100)
    for k, (voice, singers) in enumerate(voices):
        for d in range(draws):
            torch.manual_seed(1000 * d + n)
            with torch.no_grad():
                one, two = voice(*given, place(r["singer"], singers), twice=True)
            for a, b in own:
                s = slice(int(a * hybrid.RATE), min(int(b * hybrid.RATE), len(x), one.shape[1]))
                far[n, k] += float(hybrid.distance(one[:, s], x[None, s], two[:, s])) / draws / len(own)
val = np.array([r["part"] == "val" for r, _ in rows])
for name, some in (("all", val | True), ("val alone", val)):
    a, b = np.median(far[some], 0)
    print(f"over F sharp 5, {name}: {some.sum()} takes; today {a:.4f} new {b:.4f}, {100 * (b / a - 1):+.1f} %; nearer than today's in {(far[some, 1] < far[some, 0]).sum()}", "" if name != "all" else f"; at most +0: {'HOLDS' if b <= a else 'FAILS'}")
