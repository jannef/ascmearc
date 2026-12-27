"""What the lessons charge for a low note's first partial: the network's two draws at a learned low note, their first partial turned from as strong as the player's to 40 dB under it, all else as it is.
    first_cost.py CHECKPOINT-rest.pt LESSONS.pt PLAYER FROM TO"""
import sys
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument, gaps
hybrid = instrument.hybrid; H, R = hybrid.HOP, instrument.RATE; ck, lessons, who_, lo, hi = sys.argv[1:]; lo, hi = int(lo), int(hi); SIZES = (256, 512, 1024, 2048, 4096); torch.manual_seed(1)
v, singers, _ = calm.load(ck); v.guard = False; at = list(singers); n = 160; D = (10, 5, 0, -5, -10, -20, -40); all_ = {}
for t in torch.load(lessons + '.0', map_location='cpu'):
    if t['part'] != 'train' or t['singer'] != who_: continue
    f = t['f0'].numpy(); key = 69 + 12 * np.log2(np.maximum(f, 20) / 440); good = (t['unlike'].numpy() < .5); level_ = t['level'].numpy(); done = {}
    for a in range(0, len(f) - n, 40):
        k = int(round(key[a + n // 2]))
        if not (lo <= k <= hi and good[a:a + n].all() and abs(key[a:a + n] - k).max() < .6 and level_[a:a + n].min() > level_.max() - 25) or done.get(k, 0) >= 2: continue
        done[k] = done.get(k, 0) + 1; b = t['sound'].reshape(-1)[a * H:(a + n) * H].float()[None]
        f0, level, bright = (t[q][a:a + n].float()[None] for q in ('f0', 'level', 'bright')); vowel = torch.zeros(1, n, hybrid.VOWELS); vowel[..., 0] = 1; who = torch.zeros(1, len(at)); who[0, at.index(who_)] = 1
        with torch.no_grad(): x, c = (y[:, :b.shape[1]] for y in v(f0, level, bright, torch.ones(1, n, dtype=torch.bool), vowel, who, twice=True))
        size = 1 / b.square().mean().sqrt(); b = b * size; g = 1 / x.square().mean().sqrt(); x, c = x * g, c * g; F = torch.fft.rfftfreq(b.shape[1], 1 / R); mid = float(f0.median()); near = ((F - mid).abs() < .5 * mid).float(); near = near * torch.clamp(5 * (1 - (F - mid).abs() / (.5 * mid)), 0, 1)
        first = lambda y: float((torch.fft.rfft(y) * near).abs().square().sum().sqrt()); row = []
        for d in D:
            turn = lambda y: torch.fft.irfft(torch.fft.rfft(y) * (1 + near * (first(b) / first(y) * 10 ** (d / 20) - 1)), b.shape[1])
            X, C = turn(x), turn(c); row.append([float(hybrid.distance(X, b, C, (s,))) for s in SIZES] + [float(hybrid.distance(X, b, C)), float(gaps.apart(X, b, C, f0, gaps.held(f0, torch.ones(1, n)), read=gaps.partials))])
        all_.setdefault(k, []).append(row)
m = np.array([np.mean(r, 0) for _, r in sorted(all_.items())]); print(sum(map(len, all_.values())), 'excerpts of 0.8 s, keys', sorted(all_)); print('first partial beside the player\'s, dB', *D)
for j, name in enumerate([*SIZES, 'the lesson\'s mean', 'the partials\' own']): z = m[:, :, j].mean(0); print(f'window {name}: ' + ' '.join(f'{q:.4f}' for q in z), f'| least at {D[int(z.argmin())]:+d}; 20 dB too weak costs {z[5] - z[2]:+.4f}, {100 * (z[5] - z[2]) / z[2]:+.1f} %')
