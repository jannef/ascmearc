"""Other places for a kind's four players in an artists.toml: voice and usual replaced, all else kept.   reseat.py ARTISTS.toml ID CHECKPOINT-rest.pt LESSONS.pt place place place place (each name=share,name=share@SHIFT: the usual brightness so many dB other than the players')  > new"""
import re, sys
import numpy as np, torch
at, who, ck, lessons, *places = sys.argv[1:]; state = torch.load(ck, map_location='cpu'); names = list(state['singers']); seat = next(v for k, v in state['net'].items() if 'who' in k and k.endswith('weight') and len(names) in v.shape).numpy(); seat = seat if seat.shape[0] == len(names) else seat.T
learned = [t for t in torch.load(lessons + '.0', map_location='cpu') if t['part'] == 'train']; row = lambda v, n=4: str([round(float(x), n) for x in v])
of = lambda T, k: float(torch.cat([t[k][(t['unlike'] < .5) & (t['level'] > t['level'].max() - 25)] for t in T]).median()); mid = {s: np.array([of([t for t in learned if t['singer'] == s], k) for k in ('level', 'bright')]) for s in {t['singer'] for t in learned}}
parts = open(at).read().split('[[artist]]'); k = 0
for i, p in enumerate(parts):
    if f'id = "{who}"' not in p or i == 0: continue
    told, _, shift = places[k].partition('@'); w = {a: float(b) for a, b in (x.split('=') for x in told.split(','))}; z = sum(w.values()); k += 1
    p = re.sub(r'(?m)^voice = .*', lambda _: 'voice = ' + row(sum(b / z * seat[names.index(a)] for a, b in w.items())), p); m = row(sum(b / z * mid[a] for a, b in w.items()) + [0, float(shift or 0)], 2); parts[i] = re.sub(r'(?m)^usual = .*', lambda _: 'usual = [' + ', '.join([m] * 5) + ']', p)
assert k == len(places); sys.stdout.write('[[artist]]'.join(parts))
