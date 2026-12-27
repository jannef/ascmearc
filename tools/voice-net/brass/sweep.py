"""Held notes, key by key and brightness by brightness: how far the noise between the partials lies under them, 1.2 to 3 kHz.   sweep.py CHECKPOINT-rest.pt LESSONS.pt KIND [KEYS...]"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), *(str(HERE.parent / d) for d in ("clarinet", "instruments", "curves"))]
import calm  # noqa: E402  # isort: skip
import torch  # noqa: E402
import voice as instrument  # noqa: E402
from group import PLACES  # noqa: E402

ck, lessons, kind, *keys = sys.argv[1:]; keys = [int(k) for k in keys] or range(58, 75)
voice, names, _ = calm.load(ck); names = list(torch.load(ck, map_location="cpu")["singers"]); T = [t for t in torch.load(lessons + ".0", map_location="cpu") if t["part"] == "train"]
med = lambda n: float(torch.cat([t[n][(t["unlike"] < .5) & (t["level"] > t["level"].max() - 25)] for t in T]).median()); L, B = med("level"), med("bright")
n = int(2.2 * instrument.RATE) // instrument.HOP; share = torch.zeros(1, len(names)); share[0, [names.index(p) for p in PLACES[kind][:2]]] = .5
vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1; sung = torch.ones(1, n, dtype=torch.bool); sung[:, :60] = False; sung[:, -60:] = False
print("noise under the partials, dB; brighter than its middle by      " + " ".join(f"{b:+5d}" for b in (-9, -6, -3, 0, 3, 6, 9)))
for lev in (-6, 2):
    for k in keys:
        row = []
        for b in (-9, -6, -3, 0, 3, 6, 9):
            f = torch.full((1, n), 440 * 2 ** ((k - 69) / 12)); l = torch.where(sung, torch.tensor(L + lev), torch.tensor(-34.)); y = instrument.play(voice, [f, l, torch.full((1, n), B + b), sung, vowel, share], 1).numpy().ravel()
            r = instrument.RATE; w = y[int(.8 * r):int(1.6 * r)]; F = np.fft.rfftfreq(1 << 17, 1 / r); P = np.abs(np.fft.rfft(w * np.hanning(len(w)), 1 << 17)) ** 2; band = (F > 1200) & (F < 3000); f0 = float(f[0, 0]); d = abs(F - np.maximum(np.round(F / f0), 1) * f0)
            row.append(10 * np.log10(P[band & (d < 20)].mean() / P[band & (d > .25 * f0)].mean()))
        print(f"loud {lev:+d} key {k}  " + " " * 47 + " ".join(f"{v:5.0f}" for v in row))
