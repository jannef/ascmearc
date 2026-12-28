"""What needs to know which sound stands where: MARKS are (sign, from, to) in seconds, IPA, nothing where there is silence.

Every figure is of one place, in dB, and named `sign or kind: what`. `beside the voice` is beside its usual loudness in the 3 s around.
s ʃ ç x f z: a band's strength in the middle half, beside the voice
l ʁ r j v:   a band's strength in the middle half beside the nearest vowel's: how deep the hole is that it cuts
             (read too shallow over 20 dB: the bands' slopes let their neighbours in)
m n ŋ:       1 to 4 kHz beside under 1 kHz, against the voice's own mean vowel; and the last third's loudness beside the first's
stop after a hiss, last stop, other stop (p t k, in 2.5 to 11 kHz, 5 ms windows):
  closure under the sound before; burst over the closure: the highest rise after the lowest point so far, so that air that leaves before
  the closure is no burst; what is under -80 dB counts as -80; 1 let go (a burst of 6 dB or more), 1 run together (neither a fall nor a burst of 6 dB)
last sound: what comes after it: the loudest 10 ms of 1 to 11 kHz, 60 to 200 ms after a sound that no mark follows for 250 ms, beside
  the voice: a breath, a hall, or a noise that should not be there
A mark that lies wrong by more than half a sound gives wrong figures: marks of people's are by hand or by an aligner, ours by the score."""
import numpy as np

from sound import RATE, SOUNDING, band, course, db, usual

BANDS = ((100, 1000), (1000, 2000), (2000, 3000), (3000, 6000), (6000, 11000), (11000, 16000))
NAMES = [f"kHz {a / 1000:g}-{b / 1000:g}" for a, b in BANDS]
HISS, HOLE, HUM, STOP = ("s", "ʃ", "ç", "x", "f", "z"), ("l", "ʁ", "r", "j", "v"), ("m", "n", "ŋ"), ("p", "t", "k")
MS, STEP = RATE // 1000, 2  # a course's step, ms


def vowel(sign):
    return sign[:1] in set("aeiouæɑɒɔəɛɜɪʊʌyøœʏɐ") and "̯" not in sign


def find(sound, marks):
    x, out, end = sound.x, [], len(sound.x) / RATE
    marks = [(s.replace("ː", ""), max(a, 0.0), min(b, end)) for s, a, b in marks if min(b, end) - max(a, 0) >= 0.01]
    tracks = [course(band(x, *b), 10 * MS, STEP * MS) if b[1] <= sound.top * 1.02 else None for b in BANDS]
    middle, low = course(band(x, 1000, 4000), 10 * MS, STEP * MS), tracks[0]
    stops = course(band(x, 2500, 11000), 5 * MS, STEP * MS)
    after_all = course(band(x, 1000, 11000), 10 * MS, STEP * MS)
    near = usual(x)

    def mean(c, a, b):
        i = min(int(a * 1000 / STEP), len(c) - 1)
        return float(db(c[i : max(int(b * 1000 / STEP), i + 1)].mean() / SOUNDING**2))

    def half(c, a, b):
        return mean(c, a + (b - a) / 4, b - (b - a) / 4)

    add = lambda name, at, value: out.append(dict(name=name, at=at, value=float(value)))
    vowels = [(s, a, b) for s, a, b in marks if vowel(s) and b - a >= 0.04]
    colour = [half(middle, a, b) - half(low, a, b) for _, a, b in vowels]
    for k, (sign, a, b) in enumerate(marks):
        here = near[min(int((a + b) / 2 * 20), len(near) - 1)]
        before = marks[k - 1] if k and a - marks[k - 1][2] < 0.02 else None
        after = marks[k + 1] if k + 1 < len(marks) and marks[k + 1][1] - b < 0.02 else None
        if b + 0.1 <= end and (k + 1 == len(marks) or marks[k + 1][1] - b >= 0.25):
            rest = after_all[int((b + 0.06) * 1000 / STEP) : int((b + 0.2) * 1000 / STEP)]
            add("last sound: what comes after it", b, max(db(rest.max() / SOUNDING**2), -80) - here)
        if sign in HISS and b - a >= 0.04:
            for name, t in zip(NAMES, tracks):
                if t is not None:
                    add(f"{sign}: {name}", a, half(t, a, b) - here)
        if sign in HOLE and b - a >= 0.03:
            beside = [v for v in vowels if min(abs(v[1] - b), abs(v[2] - a)) < 0.02]
            if beside:
                _, p, q = min(beside, key=lambda v: min(abs(v[1] - b), abs(v[2] - a)))
                for name, t in zip(NAMES, tracks):
                    if t is not None:
                        add(f"{'r' if sign == 'ʁ' else sign}: {name} beside its vowel", a, half(t, a, b) - half(t, p, q))
        if sign in HUM and b - a >= 0.04 and len(colour) >= 5:
            add("hum: colour beside the mean vowel", a, half(middle, a, b) - half(low, a, b) - np.median(colour))
            if b - a >= 0.12:
                third = (b - a) / 3
                add("long hum: its last third beside its first", a, mean(low, b - third, b - 0.01) - mean(low, a + 0.01, a + third))
        if sign in STOP and before and before[2] - before[1] >= 0.03:
            kind = "stop after a hiss" if before[0] in HISS else "last stop" if after is None else "other stop"
            i, j = int((a - 0.01) * 1000 / STEP), int((b + (0.04 if after is None else 0.01)) * 1000 / STEP)
            level = np.maximum(db(stops[max(i, 0) : j] / SOUNDING**2), -80)
            up = level - np.minimum.accumulate(level)
            top = int(np.argmax(up))
            burst = up[top]
            closed = half(stops, before[1], before[2]) - (level[: top + 1] if burst >= 6 else level).min()
            add(f"{kind}: closure under the sound before", a, closed)
            add(f"{kind}: let go", a, burst >= 6)
            add(f"{kind}: run together", a, burst < 6 and closed < 6)
            if burst >= 6:
                add(f"{kind}: burst over the closure", a, burst)
                add(f"{kind}: burst beside the voice", a, level[top] - here)
    return out
