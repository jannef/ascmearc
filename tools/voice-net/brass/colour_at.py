"""Tone colour of held notes at the game's places against the recorded players', key by key: partials 1 to 12, dB of the note's strongest dozen, mean difference.
    colour_at.py CHECKPOINT-rest.pt LESSONS.pt ID FROM TO ARTISTS.toml ...          players: learned takes, frames near two loudnesses (6 dB under that player's middle, 2 over); each player counts alike"""
import sys, tomllib
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
ck, lessons, who, lo, hi, *tomls = sys.argv[1:]; R, H = instrument.RATE, instrument.HOP; lo, hi = int(lo), int(hi); n = 280; W = 4096; win = np.hanning(W); F = np.fft.rfftfreq(2 * W, 1 / R); LOUD = (-6, 2)
def partials(p, f0):
    q = np.array([p[abs(F - h * f0) < .3 * f0].max() if h * f0 < 16000 else 1e-9 for h in range(1, 13)]); return 10 * np.log10(q / q.sum() + 1e-6)
T = [t for t in torch.load(lessons + '.0', map_location='cpu') if t['part'] == 'train']; heard = {}
for s in sorted({t['singer'] for t in T}):
    mine = [t for t in T if t['singer'] == s]; mid = float(torch.cat([t['level'][(t['unlike'] < .5) & (t['level'] > t['level'].max() - 25)] for t in mine]).median())
    for t in mine:
        f0, level = t['f0'].numpy(), t['level'].numpy() - mid; key = 69 + 12 * np.log2(np.maximum(f0, 20) / 440); y = t['sound'].numpy().astype(float).ravel(); good = (t['unlike'].numpy() < .5) & (abs(key - np.round(key)) < .4)
        for i in range(24, len(f0) - 24, 12):
            k = int(round(key[i]))
            if not (lo <= k <= hi and good[i - 16:i + 17].all() and abs(key[i - 16:i + 17] - key[i]).max() < .5): continue
            half = [j for j, l in enumerate(LOUD) if abs(level[i] - l) < 3]; a = i * H - W // 2
            if not half or a < 0 or a + W > len(y): continue
            heard.setdefault((k, half[0]), {}).setdefault(s, []).append(partials(abs(np.fft.rfft(y[a:a + W] * win, 2 * W)) ** 2, f0[i]))
real = {at: {s: np.median(v, 0) for s, v in of.items() if len(v) >= 8} for at, of in heard.items()}; real = {at: of for at, of in real.items() if of}
print(len(real), 'of', 2 * (hi - lo + 1), 'places on the keyboard heard; players per place', np.round(np.mean([len(v) for v in real.values()]), 1))
between = [abs(a - np.mean([b for o, b in of.items() if o != s], 0)).mean() for of in real.values() if len(of) > 1 for s, a in of.items()]; print(f'a recorded player against the others\' mean: {np.mean(between):.2f} dB')
voice, names, _ = calm.load(ck); seats = next(p for k, p in voice.net.named_parameters() if k.endswith('trunk.who.weight')); share = torch.zeros(1, seats.shape[0]); share[0, 0] = 1
sung = torch.ones(1, n, dtype=torch.bool); sung[:, :60] = sung[:, -60:] = False; vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1; all_ = {}
for toml in tomls:
    rows = []
    for i, a in enumerate(a for a in tomllib.load(open(toml, 'rb'))['artist'] if a['id'] == who):
        with torch.no_grad(): seats[0] = torch.tensor(a['voice'], dtype=seats.dtype)
        voice.net.size = a['size']; level, bright = a['usual'][0]; off = {}
        for (k, j), of in real.items():
            f0 = 440 * 2 ** ((k - 69) / 12); y = instrument.play(voice, [torch.full((1, n), f0), torch.where(sung, torch.tensor(level + LOUD[j]), torch.tensor(-34.0)), torch.full((1, n), bright), sung, vowel, share], 1).numpy().ravel()
            ours = partials(np.mean([abs(np.fft.rfft(y[b:b + W] * win, 2 * W)) ** 2 for b in range(int(.5 * R), int(1.05 * R), W // 2)], 0), f0); mean = np.mean(list(of.values()), 0); off[k, j] = [abs(ours - mean).mean(), min(abs(ours - v).mean() for v in of.values()), *(ours - mean)[:4]]
        m = np.array(list(off.values())); rows.append(m); third = [np.mean([v[0] for (k, _), v in off.items() if a <= k < a + 7]) for a in range(lo, hi + 1, 7)]
        print(f'{Path(toml).parent.name} {i + 1}: from the players\' mean {m[:, 0].mean():.2f} dB, softer {np.mean([v[0] for (_, j), v in off.items() if j == 0]):.2f}, louder {np.mean([v[0] for (_, j), v in off.items() if j == 1]):.2f}; from the nearest {m[:, 1].mean():.2f}; by seven keys', ' '.join(f'{x:.2f}' for x in third), '; partials 1 to 4 lean', ' '.join(f'{x:+.1f}' for x in m[:, 2:].mean(0)), flush=True)
    all_[toml] = np.mean([r[:, :2].mean(0) for r in rows], 0); print(f'{toml}: the four, {all_[toml][0]:.2f} from the mean, {all_[toml][1]:.2f} from the nearest', flush=True)
