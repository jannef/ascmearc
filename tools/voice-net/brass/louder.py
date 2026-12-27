"""How much louder a section plays from other places: held notes, four players, the mean power, dB of one artists.toml over the other's.   louder.py CHECKPOINT-rest.pt OLD.toml NEW.toml ID KEY..."""
import sys, tomllib
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
ck, old, new, who, *keys = sys.argv[1:]; R = instrument.RATE; n = 240; nets = [calm.load(c)[0] for c in (ck.split(',') * 2)[:2]]  # OLD-rest.pt,NEW-rest.pt where the network is another too
sung = torch.ones(1, n, dtype=torch.bool); sung[:, :50] = sung[:, -50:] = False; vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1; F = np.fft.rfftfreq(1 << 16, 1 / R)
f2 = F ** 2; ear = (12194 ** 2 * f2 ** 2 / ((f2 + 20.6 ** 2) * np.sqrt((f2 + 107.7 ** 2) * (f2 + 737.9 ** 2)) * (f2 + 12194 ** 2))) ** 2
def loud(toml, rel, voice):
    out = []; seats = next(p for k, p in voice.net.named_parameters() if k.endswith('trunk.who.weight')); share = torch.zeros(1, seats.shape[0]); share[0, 0] = 1
    for a in (a for a in tomllib.load(open(toml, 'rb'))['artist'] if a['id'] == who):
        with torch.no_grad(): seats[0] = torch.tensor(a['voice'], dtype=seats.dtype)
        voice.net.size = a['size']; level, bright = a['usual'][0]
        for key in map(int, keys):
            y = instrument.play(voice, [torch.full((1, n), 440 * 2 ** ((key - 69) / 12)), torch.where(sung, torch.tensor(level + rel), torch.tensor(-34.0)), torch.full((1, n), bright), sung, vowel, share], 1).numpy().ravel()[int(.4 * R):int(.9 * R)]
            p = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 16)) ** 2; out.append([p.sum(), (p * ear).sum()])
    return 10 * np.log10(np.reshape(out, (-1, len(keys), 2)).mean(0))
for rel in (-6, 2):
    d = loud(new, rel, nets[1]) - loud(old, rel, nets[0]); print(f'told {rel:+d}: new over old, dB, plain / as the ear weighs:', ' '.join(f'{k} {x:+.1f}/{e:+.1f}' for k, (x, e) in zip(keys, d)), '| mean', d.mean(0).round(1))
