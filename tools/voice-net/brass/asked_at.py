"""How loud a section's held notes come out for what they are told, key by key: each key against the middle of all, dB; one line a net.   asked_at.py KEYS_FROM TO ID CKPT=ARTISTS.toml ..."""
import sys, tomllib
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
lo, hi, who, *pairs = sys.argv[1:]; R = instrument.RATE; n = 200; sung = torch.ones(1, n, dtype=torch.bool); sung[:, :40] = sung[:, -40:] = False; vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1
for pair in pairs:
    ck, toml = pair.split('='); voice = calm.load(ck)[0]; seats = next(p for k, p in voice.net.named_parameters() if k.endswith('trunk.who.weight')); share = torch.zeros(1, seats.shape[0]); share[0, 0] = 1; out = []
    for key in range(int(lo), int(hi) + 1):
        row = []
        for a in (a for a in tomllib.load(open(toml, 'rb'))['artist'] if a['id'] == who):
            with torch.no_grad(): seats[0] = torch.tensor(a['voice'], dtype=seats.dtype)
            voice.net.size = a['size']; level, bright = a['usual'][0]; y = instrument.play(voice, [torch.full((1, n), 440 * 2 ** ((key - 69) / 12)), torch.where(sung, torch.tensor(level), torch.tensor(-34.0)), torch.full((1, n), bright), sung, vowel, share], 1).numpy().ravel()[int(.35 * R):int(.75 * R)]
            row.append(10 * np.log10((y ** 2).mean() + 1e-12) - level)
        out.append(np.mean(row))
    out = np.array(out); print(Path(toml).parent.name, 'middle', round(float(np.median(out)), 1), '|', ' '.join(f'{v:+.1f}' for v in out - np.median(out)), flush=True)
