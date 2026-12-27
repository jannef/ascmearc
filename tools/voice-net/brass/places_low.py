"""Places tried on a taught network: held low notes' partials 1 and 2 against the players', and the noise under the partials.
    places_low.py CHECKPOINT-rest.pt LESSONS.pt PARTIALS.txt FROM TO NOISE_KEYS name=share,name=share ...     (each argument one place)"""
import re, sys
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('brass', 'clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
from sweep import under, BRIGHT
ck, lessons, told, lo, hi, noisy = sys.argv[1:7]; R = instrument.RATE; n = 280; P = {}
for k, half, row in re.findall(r'key (\d+) (softer|louder) .*?: +([-\d ]+?) \|', Path(told).read_text()): P[int(k), half] = [float(v) for v in row.split()[:2]]
voice, names, _ = calm.load(ck); seats = next(p for k, p in voice.net.named_parameters() if k.endswith('trunk.who.weight')); own = seats.detach().clone()
learned = [t for t in torch.load(lessons + '.0', map_location='cpu') if t['part'] == 'train']; mid = {}
of = lambda T, k: float(torch.cat([t[k][(t['unlike'] < .5) & (t['level'] > t['level'].max() - 25)] for t in T]).median())
for s in {t['singer'] for t in learned}: T = [t for t in learned if t['singer'] == s]; mid[s] = np.array([of(T, 'level'), of(T, 'bright')])
share = torch.zeros(1, seats.shape[0]); share[0, 0] = 1; sung = torch.ones(1, n, dtype=torch.bool); sung[:, :60] = sung[:, -60:] = False; vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1
def held(key, loud, level, bright): f0 = 440 * 2 ** ((key - 69) / 12); return f0, instrument.play(voice, [torch.full((1, n), f0), torch.where(sung, torch.tensor(level + loud), torch.tensor(-34.0)), torch.full((1, n), bright), sung, vowel, share], 1).numpy().ravel()[int(.5 * R):int(1.1 * R)]
for word in sys.argv[7:]:
    told_, _, shift = word.partition('@'); w = {a: float(b) for a, b in (x.split('=') for x in told_.split(','))}; z = sum(w.values()); w = {a: b / z for a, b in w.items()}
    with torch.no_grad(): seats[0] = sum(b * own[list(names).index(a)] for a, b in w.items())
    level, bright = (float(x) for x in sum(b * mid[a] for a, b in w.items())); bright += float(shift or 0); low = []
    for key in range(int(lo), int(hi) + 1):
        for half, loud in (('softer', -6), ('louder', 2)):
            f0, y = held(key, loud, level, bright); p = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 17)) ** 2; F = np.fft.rfftfreq(1 << 17, 1 / R); q = 10 * np.log10(np.array([p[abs(F - h * f0) < .25 * f0].max() for h in range(1, 13)]) + 1e-9); q -= q.max(); low.append((q[0] - P[key, half][0], q[1] - P[key, half][1]))
    low = np.array(low); no = []
    for key in (int(k) for k in noisy.split(',')): no.append(min(under(held(key, loud, level, bright + b)[1], 440 * 2 ** ((key - 69) / 12), 1200, 6000) for loud in (-6, 2) for b in BRIGHT))
    print(f'{word:44} first: over 6 off {(abs(low[:, 0]) > 6).sum():2d}, middle {np.median(low[:, 0]):+4.0f}, worst {low[:, 0].min():+4.0f} {low[:, 0].max():+4.0f} | second: {(abs(low[:, 1]) > 6).sum():2d}, {np.median(low[:, 1]):+4.0f}, {low[:, 1].min():+4.0f} {low[:, 1].max():+4.0f} | noise', ' '.join(f'{x:.0f}' for x in no), '|', ' '.join(f'{x:+.0f}' for x in low[:, 0]), flush=True)
