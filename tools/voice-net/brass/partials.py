"""The balance of the lowest partials: the real players beside the network from their own curves, key by key.

    partials.py CHECKPOINT-rest.pt LESSONS.pt NAMES|all FROM TO [HOW_MANY=8]

Partials 1 to 8 of held stretches of 0.3 s, dB under the strongest partial; soft and louder half of each player's own loudness told apart."""
import sys, collections
from pathlib import Path
import numpy as np, torch
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('brass', 'clarinet', 'instruments', 'curves')]
import calm, voice as instrument
ck, lessons, names, lo, hi = sys.argv[1:6]; lo, hi = float(lo), float(hi); R, H, W = instrument.RATE, instrument.HOP, 60
voice, singers, _ = calm.load(ck); G = collections.defaultdict(list); m = int(W * H)
def levels(y, f0):
    P = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 17)) ** 2; f = np.fft.rfftfreq(1 << 17, 1 / R)
    p = np.array([P[abs(f - k * f0) < .25 * f0].max() for k in range(1, 13)]); return 10 * np.log10(p / p.max())
for t in torch.load(lessons + '.0', map_location='cpu'):
    if names != 'all' and t['singer'] not in names.split(','): continue
    f, l, u = (t[k].numpy().astype(float) for k in ('f0', 'level', 'unlike')); key = 69 + 12 * np.log2(np.maximum(f, 1) / 440)
    at = [a for a in range(0, len(f) - W, W) if (u[a:a + W] < .5).all() and np.ptp(key[a:a + W]) < 1 and lo - .5 <= np.median(key[a:a + W]) < hi + .5 and l[a:a + W].min() > l.max() - 40]
    if not at: continue
    n = len(f); real = t['sound'].numpy().astype(float) / 32767; a0, a1 = max(0, at[0] - 200), min(n, at[-1] + W + 200)
    if a1 - a0 > 200 * 90: at = [a for a in at if a < a0 + 200 * 89]; a1 = a0 + 200 * 90
    cut = {k: v[a0:a1] if torch.is_tensor(v) and v.dim() and len(v) == n else v for k, v in t.items()}; ours = instrument.play(voice, instrument.given(cut, singers), 1).numpy().ravel().astype(float)
    for a in at:
        s, o = real[a * H:a * H + m], ours[(a - a0) * H:(a - a0) * H + m]
        if len(s) < m or len(o) < m: continue
        k, f0 = int(round(np.median(key[a:a + W]))), np.median(f[a:a + W]); G[k].append((np.median(l[a:a + W]), t['singer'], t['part'], levels(s, f0), levels(o, f0)))
row = lambda v: ' '.join(f'{x:4.0f}' for x in v)
print('dB under the strongest partial, middles; partials 1 to 8: player | network')
for k in sorted(G):
    g = G[k]; mid = np.median([x[0] for x in g])
    for name, q in (('softer', [x for x in g if x[0] <= mid]), ('louder', [x for x in g if x[0] > mid])):
        if not q: continue
        a, b = (np.median([x[i] for x in q], 0)[:8] for i in (3, 4)); print(f'key {k} {name} {len(q):3d} by {dict(collections.Counter(x[1] for x in q))}: {row(a)} | {row(b)} | off {row(b - a)}')
