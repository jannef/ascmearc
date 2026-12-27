"""Lessons without the low notes of the players whose recordings lack everything under some hertz (lowcut.py). Their other notes stay. Cut in the quietest place between two notes.  nolow.py LESSONS.pt.0 LOWEST_KEY PLAYER..."""
import os, sys
import numpy as np, torch
at = sys.argv[1]; LOW = float(sys.argv[2]) - .5; T = torch.load(at, map_location='cpu'); H = 220; out = []; lost = 0
for t in T:
    if t['singer'] not in sys.argv[3:] or t['part'] == 'test': out.append(t); continue
    f, u, l = (t[k].numpy() for k in ('f0', 'unlike', 'level')); n = len(f); on = (u < .5) & (l > l.max() - 45); key = 69 + 12 * np.log2(np.maximum(f, 1) / 440)
    e = np.flatnonzero(np.diff(np.r_[0, on, 0])); runs = [[a, b] for a, b in zip(e[::2], e[1::2]) if b - a > 10]; whole = []
    for a, b in runs:  # a hole of under 0.1 s is within a note
        if whole and a - whole[-1][1] < 20 and abs(np.median(key[a:b]) - np.median(key[slice(*whole[-1])])) < .7: whole[-1][1] = b
        else: whole.append([a, b])
    cuts = [0] + [p[1] + int(np.argmin(l[p[1]:max(q[0], p[1] + 1)])) for p, q in zip(whole, whole[1:])] + [n]
    keep = np.zeros(n, bool)
    for (a, b), c, d in zip(whole, cuts, cuts[1:]):
        v = key[a:b][u[a:b] < .5]; low = np.percentile(v, 10) < LOW; keep[c:d] = not low; lost += low * (d - c) / 200
    if keep.sum() < 400: continue
    s = np.repeat(keep, H); new = {k: (v[torch.from_numpy(keep)] if torch.is_tensor(v) and v.dim() and len(v) == n else v) for k, v in t.items()}; new['sound'] = t['sound'][:n * H][torch.from_numpy(s)]; out.append(new)
    v = 69 + 12 * np.log2(new['f0'].numpy()[new['unlike'].numpy() < .5] / 440); print(t['id'], f"{n / 200:.1f} s to {keep.sum() / 200:.1f}; still under it: {(v < LOW).sum() / 200:.2f} s")
torch.save(out, at + '.tmp'); os.replace(at, at + '.with-low'); os.replace(at + '.tmp', at); print(f'{lost:.0f} s taken out')
