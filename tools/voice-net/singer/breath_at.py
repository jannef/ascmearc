"""What a share less than whole of the two draws' own distance does to the breath: the noise of both draws turned by G dB, where the distance is least. Learned takes only.
    breath_at.py CHECKPOINT-rest.pt LESSONS.pt.0"""
import sys
from pathlib import Path
import numpy as np
C = Path(__file__).resolve().parent.parent; sys.path[:0] = [str(C / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
hybrid = instrument.hybrid; H = hybrid.HOP; n = 300; G = np.arange(-10, 7, 2); E = (1, .98, .95, .9, .8, 0); all_ = []
v, singers, _ = calm.load(sys.argv[1]); v.guard = False; at = list(singers)
T = [t for t in torch.load(sys.argv[2], map_location='cpu') if t['part'] == 'train' and len(t['f0']) > 3 * n]
for i, t in enumerate(T[:: max(1, len(T) // 24)][:24]):
    a = len(t['f0']) // 3; b = t['sound'].reshape(-1)[a * H:(a + n) * H].float()[None]; size = b.square().mean().sqrt(); b = b / size
    f0, level, bright = (t[k][a:a + n].float()[None] for k in ('f0', 'level', 'bright')); vowel = torch.zeros(1, n, hybrid.VOWELS); vowel[..., 0] = 1; who = torch.zeros(1, len(at)); who[0, at.index(t['singer'])] = 1; row = []
    for g in G:
        v.breath = float(g); torch.manual_seed(i)
        with torch.no_grad():
            x, c = (y[:, :b.shape[1]] for y in v(f0, level, bright, level > level.max() - 30, vowel, who, twice=True)); 
            if g == G[0]: gain = 1 / x.square().mean().sqrt()
            x, c = x * gain, c * gain; whole = float(hybrid.distance(x, b, c)); own = float(hybrid.distance(x, b) + hybrid.distance(c, b)) - whole
        row.append([whole + (1 - e) * own for e in E])
    all_.append(row)
m = np.mean(all_, 0); print('breath, dB:', *G)
for j, e in enumerate(E):
    k = int(np.argmin(m[:, j])); q = m[max(0, k - 1):k + 2, j]; best = G[k] + (0 if len(q) < 3 else (q[0] - q[2]) / (q[0] - 2 * q[1] + q[2])); print(f'share {e:4}: least at {best:+.1f} dB |', ' '.join(f'{x:.3f}' for x in m[:, j]))
