"""How unlike a section's players are: partials 1 to 16 of held notes, in dB of the note, each pair's mean difference; and beside it two recorded players' places.   unlike.py CHECKPOINT-rest.pt ARTISTS.toml ID KEY..."""
import sys, tomllib, itertools
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('clarinet', 'instruments', 'curves')]
import calm, torch, voice as instrument
ck, artists, who, *keys = sys.argv[1:]; R = instrument.RATE; n = 280; voice, names, _ = calm.load(ck); seats = next(p for k, p in voice.net.named_parameters() if k.endswith('trunk.who.weight')); own = seats.detach().clone()
share = torch.zeros(1, seats.shape[0]); share[0, 0] = 1; sung = torch.ones(1, n, dtype=torch.bool); sung[:, :60] = sung[:, -60:] = False; vowel = torch.zeros(1, n, instrument.hybrid.VOWELS); vowel[..., 0] = 1
def print_of(seat, size, usual):
    with torch.no_grad(): seats[0] = torch.as_tensor(seat, dtype=seats.dtype)
    voice.net.size = size; out = []
    for key in map(int, keys):
        f0 = 440 * 2 ** ((key - 69) / 12); y = instrument.play(voice, [torch.full((1, n), f0), torch.where(sung, torch.tensor(usual[0]), torch.tensor(-34.0)), torch.full((1, n), usual[1]), sung, vowel, share], 1).numpy().ravel()[int(.5 * R):int(1.1 * R)]
        p = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 16)) ** 2; F = np.fft.rfftfreq(1 << 16, 1 / R); q = np.array([p[abs(F - h * f0) < .25 * f0].max() for h in range(1, 17)]); q = 10 * np.log10(q / q.sum() + 1e-5); out.append(q)
    return np.concatenate(out)
A = [a for a in tomllib.load(open(artists, 'rb'))['artist'] if a['id'] == who]; X = [print_of(a['voice'], a['size'], a['usual'][0]) for a in A]; print(who, 'pairs, dB', [round(float(abs(X[i] - X[j]).mean()), 1) for i, j in itertools.combinations(range(len(X)), 2)])
Y = [print_of(o, 1.0, A[0]['usual'][0]) for o in own]; print('recorded players\' places', {f'{names[i]}-{names[j]}': round(float(abs(Y[i] - Y[j]).mean()), 1) for i, j in itertools.combinations(range(len(names)), 2)})
