"""Who teaches which key: the lessons counted.
    first_by.py x LESSONS.pt ID FROM TO     seconds by key and recorded player, and each one's first partial, dB under its strongest, softer and louder"""
import sys, tomllib
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
ck, lessons, who, lo, hi, *tomls = [*sys.argv[1:]]; R, H = instrument.RATE, instrument.HOP; lo, hi = int(lo), int(hi); n = 280; W = 4096; win = np.hanning(W); F = np.fft.rfftfreq(2 * W, 1 / R); LOUD = (-6, 2)
def partials(p, f0):
    q = np.array([p[abs(F - h * f0) < .3 * f0].max() if h * f0 < 16000 else 1e-9 for h in range(1, 13)]); return 10 * np.log10(q / q.sum() + 1e-6)
T = [t for t in torch.load(lessons + '.0', map_location='cpu') if t['part'] == 'train']; heard = {}
for s in sorted({t['singer'] for t in T}):
    mine = [t for t in T if t['singer'] == s]; mid = float(torch.cat([t['level'][(t['unlike'] < .5) & (t['level'] > t['level'].max() - 25)] for t in mine]).median())
    for t in mine:
        f0, level = t['f0'].numpy(), t['level'].numpy() - mid; key = 69 + 12 * np.log2(np.maximum(f0, 20) / 440); y = t['sound'].numpy().astype(float).ravel(); good = (t['unlike'].numpy() < .5) & (abs(key - np.round(key)) < .4)
        for i in range(24, len(f0) - 24, 12):
            k = int(round(key[i]))
            if not (lo <= k <= hi and good[i - 16:i + 17].all() and abs(key[i - 16:i + 17] - key[i]).max() < .5): continue
            half = [j for j, l in enumerate(LOUD) if abs(level[i] - l) < 3]; a = i * H - W // 2
            if not half or a < 0 or a + W > len(y): continue
            heard.setdefault((k, half[0]), {}).setdefault(s, []).append(partials(abs(np.fft.rfft(y[a:a + W] * win, 2 * W)) ** 2, f0[i]))

import collections
secs = collections.Counter()
for t in T:
    key = 69 + 12 * np.log2(np.maximum(t['f0'].numpy(), 20) / 440); good = (t['unlike'].numpy() < .5) & (t['level'].numpy() > t['level'].numpy().max() - 30)
    for k, c in zip(*np.unique(np.round(key[good]).astype(int), return_counts=True)): secs[k, t['singer']] += c * H / R
names = sorted({t['singer'] for t in T}); print('all seconds', {s: round(sum(v for (k, x), v in secs.items() if x == s)) for s in names})
for k in range(lo, hi + 1): print(k, '|', ' | '.join(f"{s} {secs[k, s]:5.1f} s, " + ' '.join(f"{np.median([p[0] - p.max() for p in heard.get((k, j), {}).get(s, [])]) if len(heard.get((k, j), {}).get(s, [])) > 3 else float('nan'):+4.0f}" for j in (0, 1)) for s in names))
