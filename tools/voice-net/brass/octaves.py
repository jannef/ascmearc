"""Labels held against the sound, stretch by stretch: does a note's odd partials sound (else the label is an octave low), are there partials between (else... an octave high), are all but every third missing (a twelfth low)?
    octaves.py LESSONS.pt FROM TO"""
import sys
from pathlib import Path
import numpy as np, collections
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import torch, voice as instrument
R, H = instrument.RATE, instrument.HOP; lessons, lo, hi = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]); W = 4096; win = np.hanning(W); F = np.fft.rfftfreq(2 * W, 1 / R)
T = [t for t in torch.load(lessons + '.0', map_location='cpu') if t['part'] == 'train']; n = collections.Counter(); bad = collections.Counter(); where = []
for t in T:
    f0 = t['f0'].numpy(); level = t['level'].numpy(); key = 69 + 12 * np.log2(np.maximum(f0, 20) / 440); y = t['sound'].numpy().astype(float).ravel(); good = (t['unlike'].numpy() < .5) & (level > level.max() - 30)
    for i in range(24, len(f0) - 24, 20):
        k = int(round(key[i])); a = i * H - W // 2
        if not (lo <= k <= hi and good[i - 20:i + 21].all() and abs(key[i - 20:i + 21] - key[i]).max() < .5) or a < 0 or a + W > len(y): continue
        p = abs(np.fft.rfft(y[a:a + W] * win, 2 * W)) ** 2; at = lambda h: p[abs(F - h * f0[i]) < .2 * f0[i]].max() + 1e-9; q = 10 * np.log10([at(h) for h in range(1, 13)]); half = 10 * np.log10([at(h - .5) for h in range(1, 13)]); s = t['singer']; n[k, s] += 1
        odd = q[0::2].max() - q[1::2].max(); third = max(q[j] for j in range(12) if (j + 1) % 3) - q[2::3].max(); high = half.max() - q.max()
        for name, wrong in (('an octave low', odd < -15), ('a twelfth low', third < -15), ('an octave high', high > -6)):
            if wrong: bad[k, s, name] += 1; where.append((name, s, k))
print('stretches of 0.1 s looked at', sum(n.values()))
for name in ('an octave low', 'a twelfth low', 'an octave high'): print(name, {f'{k} {s}': f'{c} of {n[k, s]}' for (k, s, m), c in sorted(bad.items()) if m == name})
print('keys', {k: {s: n[k, s] for s in sorted({x for _, x in n}) if n[k, s]} for k in range(lo, 50)})
