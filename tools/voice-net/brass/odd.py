"""Does a taught voice sound an octave above what it is asked, where a player's labels were an octave low? Its own artist, key by key: the strongest odd partial against the strongest even one, and what sounds under the pitch, dB; a key is WRONG where the odd ones lie over 20 dB under, or something under the pitch comes within 15.  odd.py CHECKPOINT-rest.pt ARTISTS.toml ID|any FROM TO  (the sweep's way of playing)"""
import sys, tomllib
import numpy as np
from pathlib import Path
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
at, artists, who, lo, hi = sys.argv[1:]; H, R = instrument.HOP, instrument.RATE; n = 280
for a in tomllib.load(open(artists, 'rb'))['artist']:
    if who != 'any' and not a['id'].startswith(who): continue
    voice, _, _ = calm.load(at); seats = next(p for k, p in voice.net.named_parameters() if k.endswith('trunk.who.weight'))
    with torch.no_grad(): seats[0] = torch.tensor(a['voice'], dtype=seats.dtype)
    voice.net.size = a.get('size', 1.0); share = torch.zeros(1, seats.shape[0]); share[0, 0] = 1; sung = torch.ones(1, n, dtype=torch.bool); sung[:, :60] = sung[:, -60:] = False
    vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1; level, bright = a['usual'][0]
    for loud in (-6, 2):
        row = []
        for key in range(int(lo), int(hi) + 1):
            f0 = 440 * 2 ** ((key - 69) / 12); y = instrument.play(voice, [torch.full((1, n), f0), torch.where(sung, torch.tensor(level + loud), torch.tensor(-34.0)), torch.full((1, n), bright), sung, vowel, share], 1).numpy().ravel()[int(.5 * R):int(1.1 * R)]
            P = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 17)) ** 2; F = np.fft.rfftfreq(1 << 17, 1 / R); p = 10 * np.log10(np.array([P[abs(F - k * f0) < .2 * f0].max() for k in range(1, 9)]) + 1e-9); h = 10 * np.log10(np.array([P[abs(F - k * f0) < .1 * f0].max() for k in (1/3, .5, 2/3, 1.5, 2.5)]) + 1e-9).max() - p.max(); row.append((key, p[::2].max() - p[1::2].max(), h))
        seen = globals().setdefault('seen', {}); seen[a['id']] = seen.get(a['id'], 0) + (loud < 0); print(a['id'], seen[a['id']], f'{loud:+d}', f'odd partials beside even at the worst {min(r[1] for r in row):.0f} (key {min(row, key=lambda r: r[1])[0]}), below the pitch at the worst {max(r[2] for r in row):.0f} (key {max(row, key=lambda r: r[2])[0]})', ' '.join(f'WRONG {k}: {o:.0f} {b:.0f};' for k, o, b in row if o < -20 or b > -15), flush=True)
