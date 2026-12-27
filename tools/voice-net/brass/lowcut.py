"""Whose recordings lack their lowest partials? For each player partials 1 to 4 under the strongest, by where they lie in hertz: a low cut shows as a fall at the same hertz whatever the note. The real recordings alone.  lowcut.py LESSONS.pt..."""
import sys, collections
from pathlib import Path
import numpy as np, torch
R, W = 44100, 60
sys.path[:0] = [str(Path(__file__).resolve().parent), *(str(Path(__file__).resolve().parent.parent / d) for d in ('instruments', 'curves'))]
import voice as instrument
H = instrument.HOP
for lessons in sys.argv[1:]:
    G = collections.defaultdict(list); m = W * H
    for t in torch.load(lessons + '.0', map_location='cpu'):
        f, l, u = (t[k].numpy().astype(float) for k in ('f0', 'level', 'unlike')); key = 69 + 12 * np.log2(np.maximum(f, 1) / 440); real = t['sound'].numpy()
        at = [a for a in range(0, len(f) - W, W) if (u[a:a + W] < .5).all() and np.ptp(key[a:a + W]) < 1 and l[a:a + W].min() > l.max() - 30 and np.median(f[a:a + W]) < 260]
        for a in at[::max(1, len(at) // 60)]:
            s = real[a * H:a * H + m].astype(float) / 32767; f0 = np.median(f[a:a + W])
            if len(s) < m: continue
            P = np.abs(np.fft.rfft(s * np.hanning(m), 1 << 17)) ** 2; F = np.fft.rfftfreq(1 << 17, 1 / R); p = np.array([P[abs(F - k * f0) < .25 * f0].max() for k in range(1, 13)]); p = 10 * np.log10((p + 1e-9) / p.max())
            for k in range(4): G[t['singer'], int(np.digitize((k + 1) * f0, (40, 60, 80, 100, 130, 170, 220)))].append((k + 1, p[k]))
    print('==', lessons.split('/')[-1], '  hertz: under 40, 40-60, 60-80, 80-100, 100-130, 130-170, 170-220, over')
    for who in sorted({w for w, _ in G}):
        print(f'{who:5}', ' '.join(f'{np.median([v for _, v in G[who, b]]):4.0f} ({len(G[who, b]):3d})' if G.get((who, b)) else '   .      ' for b in range(8)))
