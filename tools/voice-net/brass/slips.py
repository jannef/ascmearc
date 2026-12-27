"""Notes labelled an octave or a twelfth too low: only every second (third) partial sounds, the others lie 30 dB or more under those. Says how many seconds, by player and key.  slips.py LESSONS.pt..."""
import sys, collections
from pathlib import Path
import numpy as np, torch
sys.path[:0] = [str(Path(__file__).resolve().parent), *(str(Path(__file__).resolve().parent.parent / d) for d in ('instruments', 'curves'))]
import voice as instrument
H, R, W = instrument.HOP, 44100, 40
def slipped(t):
    f, l, u = (t[k].numpy().astype(float) for k in ('f0', 'level', 'unlike')); key = 69 + 12 * np.log2(np.maximum(f, 1) / 440); real = t['sound'].numpy(); m = W * H; out = []
    for a in range(0, len(f) - W, W // 2):
        if (u[a:a + W] >= .5).any() or np.ptp(key[a:a + W]) > 1 or l[a:a + W].min() < l.max() - 30: continue
        s = real[a * H:a * H + m].astype(float) / 32767; f0 = np.median(f[a:a + W])
        if len(s) < m: continue
        P = np.abs(np.fft.rfft(s * np.hanning(m), 1 << 16)) ** 2; F = np.fft.rfftfreq(1 << 16, 1 / R); p = 10 * np.log10(np.array([P[abs(F - k * f0) < .2 * f0].max(initial=0) for k in range(1, 13)]) + 1e-9)
        for n in (2, 3):
            many = np.arange(1, 13) % n == 0
            if p[many].max() - p[~many].max() > 30: out.append((a, n, float(np.median(key[a:a + W])))); break
    return out
if __name__ == '__main__':
    for at in sys.argv[1:]:
        G = collections.Counter(); every = 0
        for t in torch.load(at + '.0', map_location='cpu'):
            every += len(t['f0']) / 200
            for a, n, k in slipped(t): G[t['singer'], t['id'], n, round(k)] += W / 2 / 200
        print('==', at.split('/')[-1], f'{sum(G.values()):.1f} s of {every:.0f}'); [print('  ', *k[:2], f'x{k[2]} labelled {k[3]}', f'{v:.1f} s') for k, v in sorted(G.items()) if v >= .2]
