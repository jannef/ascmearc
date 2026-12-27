"""Do the basses' strokes keep their bite with less breath on the low notes? The network from the real players' own curves, beside the recordings: the noise at 1.2 to 6 kHz in a stroke's first 80 ms, and later in the note, against the whole note's strength.  bite.py CHECKPOINT-rest.pt LESSONS.pt NAMES HIGHEST_KEY HOW_MANY_TAKES KEY LESS_DB: the breath less by LESS_DB (and half of it) at KEY and under, tried beside"""
import sys
from pathlib import Path

import numpy as np
import torch

sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('brass', 'clarinet', 'instruments', 'curves')]
import calm, voice as instrument
ck, lessons, names, top = sys.argv[1:5]; LOW, LESS = float(sys.argv[6]), float(sys.argv[7]); names = names.split(','); top = float(top)
voice, singers, _ = calm.load(ck); T = [t for t in torch.load(lessons + '.0', map_location='cpu') if t['singer'] in names and t['part'] == 'train']; r = 44100; rows = []
def band(y, a, b):
    y = y[int(a * r):int(b * r)]; F = np.fft.rfftfreq(8192 * 4, 1 / r); P = np.abs(np.fft.rfft(y * np.hanning(len(y)), 8192 * 4)) ** 2 / len(y); return 10 * np.log10(P[(F > 1200) & (F < 6000)].sum() + 1e-12), 10 * np.log10(P[(F > 30)].sum() + 1e-12)
for t in T[:int(sys.argv[5]) if len(sys.argv) > 5 else None]:
    n = min(len(t['f0']), 200 * 60); t = {k: v[:n] if torch.is_tensor(v) and len(v) == len(t['f0']) else v for k, v in t.items()}; hop = instrument.HOP
    u, f, l = (t[k].numpy().astype(float) for k in ('unlike', 'f0', 'level')); y = {'player': t['sound'].numpy().astype(float) / 32767}
    given = instrument.given(t, singers)
    for name, dB in (('as it is', 0), ('half', LESS / 2), ('-12', LESS)):
        voice.beyond = {'breath': [[LOW, float(dB)], [LOW + 8, 0.]], 'calm': [[40., 1.], [50., 1.]], 'lift': [[40., 0.], [50., 0.]]}; y[name] = instrument.play(voice, given, 1).numpy().ravel().astype(float)
    on = [i for i in range(20, n - 60) if u[i] < .5 and (u[i - 20:i] >= .5).all() or (i > 40 and u[i - 20:i + 20].max() < .5 and l[i + 8] - l[i - 8] > 12 and l[i + 8] - l[i - 8] == max(l[j + 8] - l[j - 8] for j in range(max(i - 20, 8), min(i + 20, n - 9))))]
    for i in on:
        if (u[i:i + 30] >= .5).any(): continue
        key = 69 + 12 * np.log2(np.median(f[i + 5:i + 30]) / 440)
        if key > top: continue
        end = i + 30
        while end < n and u[end] < .5 and l[end] > l[i:i + 40].max() - 20 and end - i < 300: end += 1
        s = i * hop / r; row = [t['singer'], key, (end - i) * hop / r]
        for name in ('player', 'as it is', 'half', '-12'):
            hi, _ = band(y[name], s - .01, s + .08); _, al = band(y[name], s, s + .3); late, _ = band(y[name], s + .15, s + .3); row += [hi - al, late - al]
        rows.append(row)
print(len(rows), 'strokes at', top, 'and under')
for who in names + ['all']:
    q = np.array([x[1:] for x in rows if who in ('all', x[0])])
    if len(q) < 4: continue
    for cut, m in (('all', q[:, 1] > 0), ('short, under 0.5 s', q[:, 1] < .5)):
        if m.sum() < 4: continue
        a = np.median(q[m][:, 2:], 0); print(f'{who} {cut} ({m.sum()}): high part of the first 80 ms, dB of the note: player {a[0]:.1f}, as it is {a[2]:.1f}, half {a[4]:.1f}, all {a[6]:.1f} | at 150 to 300 ms: player {a[1]:.1f}, as it is {a[3]:.1f}, half {a[5]:.1f}, all {a[7]:.1f}')
