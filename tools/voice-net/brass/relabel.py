"""Puts right what `slips.py` finds: a note of which only every second or third partial sounds was read that much too low; its pitch is multiplied, nothing else touched.  relabel.py LESSONS.pt.0"""
import os, sys
from pathlib import Path
import numpy as np, torch
sys.path[:0] = [str(Path(__file__).resolve().parent), *(str(Path(__file__).resolve().parent.parent / d) for d in ('instruments', 'curves'))]
from slips import slipped, W
at = sys.argv[1]; T = torch.load(at, map_location='cpu'); told = 0
for t in T:
    bad = slipped(t)
    if not bad: continue
    f = t['f0'].numpy().astype(float); key = 69 + 12 * np.log2(np.maximum(f, 1) / 440); u = t['unlike'].numpy() < .5; done = np.zeros(len(f), bool)
    for a, n, k in bad:
        if done[a + W // 2]: continue
        i, j = a, a + W  # the whole note the window lies in: as far as the pitch stays
        while i > 0 and u[i - 1] and abs(key[i - 1] - k) < .7: i -= 1
        while j < len(f) and u[j] and abs(key[j] - k) < .7: j += 1
        # the ends without a pitch belong to it too, as far as the label holds
        while i > 0 and abs(key[i - 1] - k) < .7 and not done[i - 1]: i -= 1
        while j < len(f) and abs(key[j] - k) < .7: j += 1
        share = sum(W // 2 for b, m, _ in bad if i <= b < j and m == n) / (j - i); done[i:j] = True
        print(t['id'], f'{i / 200:.2f} to {j / 200:.2f} s', f'x{n} labelled {k:.1f} -> {k + 12 * np.log2(n):.1f}', f'heard over {share:.2f} of it', '' if share > .4 else 'LEFT'); 
        if share > .4: t['f0'][i:j] *= n; told += (j - i) / 200
torch.save(T, at + '.tmp'); os.replace(at, at + '.with-slips'); os.replace(at + '.tmp', at); print(f'{told:.1f} s put right')
