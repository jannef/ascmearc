"""The game's own players on held low notes: partials 1 and 2 against the real players', as patch_low.py does for a patch.   held_low.py CHECKPOINT-rest.pt ARTISTS.toml ID PARTIALS.txt FROM TO"""
import re, sys, tomllib
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
at, artists, who, told, lo, hi = sys.argv[1:]; R = instrument.RATE; n = 280; P = {}
for k, half, row in re.findall(r'key (\d+) (softer|louder) .*?: +([-\d ]+?) \|', Path(told).read_text()): P[int(k), half] = [float(v) for v in row.split()[:2]]
for i, a in enumerate(a for a in tomllib.load(open(artists, 'rb'))['artist'] if a['id'] == who):
    voice, _, _ = calm.load(at); seats = next(p for k, p in voice.net.named_parameters() if k.endswith('trunk.who.weight'))
    with torch.no_grad(): seats[0] = torch.tensor(a['voice'], dtype=seats.dtype)
    voice.net.size = a.get('size', 1.0); share = torch.zeros(1, seats.shape[0]); share[0, 0] = 1; sung = torch.ones(1, n, dtype=torch.bool); sung[:, :60] = sung[:, -60:] = False
    vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1; level, bright = a['usual'][0]; up = a.get('brighter', 0); low = []
    for key in range(int(lo), int(hi) + 1):
        for half, loud in (('softer', -6), ('louder', 2)):
            f0 = 440 * 2 ** ((key - 69) / 12); y = instrument.play(voice, [torch.full((1, n), f0), torch.where(sung, torch.tensor(level + loud), torch.tensor(-34.0)), torch.full((1, n), bright), sung, vowel, share], 1).numpy().ravel()[int(.5 * R):int(1.1 * R)]
            p = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 17)) ** 2; F = np.fft.rfftfreq(1 << 17, 1 / R); q = 10 * np.log10(np.array([p[abs(F - h * f0) < .25 * f0].max() for h in range(1, 13)]) + 1e-9); q -= q.max(); low.append((key, half, round(q[0] - P[key, half][0]), round(q[1] - P[key, half][1])))
    print(f'{who} {i + 1}:', ' '.join(f'{k}{h[0]}:{x:+d},{b:+d}' for k, h, x, b in low), '| over 6 off:', sum(abs(x) > 6 for *_, x, b in low), 'and', sum(abs(b) > 6 for *_, x, b in low), 'of', len(low), flush=True)
