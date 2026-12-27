"""Today's patch by the networks' own bars: held notes key by key, soft and loud; the noise under the partials (sweep.py, hiss.py) and partials 1 and 2 against the players'.
    patch_low.py PLAY PATCHES PATCH LESSONS.pt PARTIALS.txt FROM TO     PARTIALS: what partials.py printed for that kind (its players' column)"""
import re, subprocess, sys, tempfile
from pathlib import Path
import numpy as np, torch
sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ('brass', 'clarinet', 'instruments', 'curves')]
from hiss import real
from sweep import under
play, patches, name, lessons, told, lo, hi = sys.argv[1:]; T = tempfile.mkdtemp()
def note(key, gain):
    Path(T, 'n').write_text(f'0.1,1.5,{key},{gain}\n'); subprocess.run([play, f'{patches}:{name}', 'solo', T + '/n', T + '/o.wav'], check=True, capture_output=True)
    w = Path(T, 'o.wav').read_bytes(); r = int.from_bytes(w[24:28], 'little'); assert w[20] == 3 and w[22] == 1; i = w.index(b'data'); y = np.frombuffer(w[i + 8:i + 8 + (len(w) - i - 8) // 4 * 4], np.float32).astype(float)
    a = y[int(.6 * r):int(1.2 * r)]; n = int(len(a) * 44100 / r); return np.interp(np.arange(n) * r / 44100, np.arange(len(a)), a) if r != 44100 else a
P = {}
for k, half, row in re.findall(r'key (\d+) (softer|louder) .*?: +([-\d ]+?) \|', Path(told).read_text()): P[int(k), half] = [float(v) for v in row.split()[:2]]
player = real(torch.load(lessons + '.0', map_location='cpu'), ['all'], (1200, 6000)); miss, low = [], []
for key in range(int(lo), int(hi) + 1):
    f0 = 440 * 2 ** ((key - 69) / 12); near = player[abs(player[:, 0] - key) <= 1.5, 1]; bar = min(15, np.quantile(near, .1) - 6) if len(near) >= 8 else 15; got = []
    for half, gain in (('softer', -10), ('louder', 0)):
        y = note(key, gain); got.append(under(y, f0, 1200, 6000)); p = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 17)) ** 2; F = np.fft.rfftfreq(1 << 17, 1 / 44100); q = 10 * np.log10(np.array([p[abs(F - h * f0) < .25 * f0].max() for h in range(1, 13)]) + 1e-12); q -= q.max()
        if (key, half) in P and key <= 46: low.append((key, half, round(q[0] - P[key, half][0]), round(q[1] - P[key, half][1])))
    if min(got) < bar: miss.append((key, round(min(got)), round(bar)))
print(f'== {name}: noise misses {len(miss)} of {int(hi) - int(lo) + 1} keys', miss); print('   first and second partial against the players:', ' '.join(f'{k}{h[0]}:{a:+d},{b:+d}' for k, h, a, b in low)); print('   over 6 dB off:', sum(abs(a) > 6 for *_, a, b in low), 'and', sum(abs(b) > 6 for *_, a, b in low), 'of', len(low), '; weaker by over 6:', sum(a < -6 for *_, a, b in low), 'and', sum(b < -6 for *_, a, b in low))
