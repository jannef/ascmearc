"""Does the lessons' distance feel a runaway? One of the two draws of the voice made D dB too loud, the other as it is: the loss, and how hard it pulls the loud one back (slope per dB). Learned takes only.
    slope.py CHECKPOINT-rest.pt LESSONS.pt.0"""
import sys
from pathlib import Path
import numpy as np
C = Path(__file__).resolve().parent.parent; sys.path[:0] = [str(C / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
hybrid = instrument.hybrid; H = hybrid.HOP; torch.manual_seed(1); n = 300; rows = {}
v, singers, _ = calm.load(sys.argv[1]); v.guard = False; at = list(singers)
T = [t for t in torch.load(sys.argv[2], map_location='cpu') if t['part'] == 'train' and len(t['f0']) > 3 * n]
for t in T[:: max(1, len(T) // 16)][:16]:
    a = len(t['f0']) // 3; b = t['sound'].reshape(-1)[a * H:(a + n) * H].float()[None]; b = b / b.square().mean().sqrt()
    f0, level, bright = (t[k][a:a + n].float()[None] for k in ('f0', 'level', 'bright')); vowel = torch.zeros(1, n, hybrid.VOWELS); vowel[..., 0] = 1; who = torch.zeros(1, len(at)); who[0, at.index(t['singer'])] = 1
    with torch.no_grad(): x, c = (y[:, :b.shape[1]] for y in v(f0, level, bright, level > level.max() - 30, vowel, who, twice=True))
    x, c = (y / y.square().mean().sqrt() for y in (x, c))
    for D in (0, 3, 6, 10, 20, 40, 80):
        gain = torch.tensor(float(D), requires_grad=True); loud = x * 10 ** (gain / 20); row = []
        for l in (hybrid.distance(loud, b, c), hybrid.distance(loud, b)): g, = torch.autograd.grad(l, gain, retain_graph=True); row += [float(l.detach()), 1000 * float(g)]
        rows.setdefault(D, []).append(row)
print(len(rows[0]), 'excerpts, middles. dB too loud | the lessons\' distance (two draws): loss, pull per dB x 1000 | to the recording alone: loss, pull x 1000')
for D, r in rows.items(): m = np.median(r, 0); print(f'{D:4d} | {m[0]:.3f} {m[1]:+8.2f} | {m[2]:.3f} {m[3]:+8.2f}')
