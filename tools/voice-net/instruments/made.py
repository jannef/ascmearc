"""Lessons made by rules, where the recordings hold too few: runs, tremolos, and short strokes, made up, played by a taught performer and set right once.

    made.py plans STROKES HELD TREMOLOS PLANS.npz      three folders of real single notes, one a file: how each stroke and each tremolo goes
    made.py lines PERFORMER PLANS.npz OUT.npz COUNT SEED [KIND]        `teach.py` mixes them in (`MADE=OUT.npz`)
    made.py land LINES.npz STEPS.npy OUT.npz SEED        the same lines, their quick notes' pitch changing over as fast as real players' does (`landed`)

    made.py judge PERFORMER KEPT.npz        lines it never heard, played without rules, beside what the rules make of them

The rules are `section.py`'s `drawn`, `bowed`, and `struck`; how a stroke rises and falls and how a tremolo dips comes from one real note each time, and the
rule only sets it on the written ones. A performer that learned from these lessons needs none of the rules.
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import section  # noqa: E402
import teach  # noqa: E402
from breath import stray  # noqa: E402
from judge import frames, open_net, perform  # noqa: E402
from phrases import LEAD, STEP, TAIL, Phrase, knows  # noqa: E402

SCALES = ([2, 2, 1, 2, 2, 2, 1], [2, 1, 2, 2, 1, 3, 1], [4, 3, 5], [3, 4, 5], [3, 3, 3, 3], [1] * 12)


def line(dice, kind=None):
    """Notes in seconds: a run, a figure over and over (a broken chord, a leap), a tremolo, or strokes with rests, often with ordinary notes about them.
    Asked for alone, `groups`: a few quick notes in small steps, a rest, and the next few somewhere else."""
    kind, out, t, key = kind or dice.choice(["run", "figure", "tremolo", "strokes"], p=[0.25, 0.2, 0.2, 0.35]), [], 0.0, int(dice.integers(56, 90))
    add = lambda long, k, rest=0.0: out.append([t, t + long, float(np.clip(k, 55, 96))])
    if dice.random() < 0.5:
        add(long := dice.uniform(0.2, 1.2), key)
        t += long
    if kind == "run":
        pace, scale, way, at = dice.uniform(0.04, 0.12), SCALES[dice.integers(len(SCALES))], dice.choice([-1, 1]), int(dice.integers(7))
        for _ in range(int(dice.integers(5, 28))):
            key, at = key + way * scale[at % len(scale)], at + way
            way = -way if dice.random() < 0.12 or not 56 < key < 92 else way
            add(pace, key)
            t += pace
    elif kind == "figure":
        pace, wide = dice.uniform(0.04, 0.13), dice.choice([5, 9, 16])
        figure = np.concatenate([[0], dice.integers(-wide, wide + 1, int(dice.integers(1, 7)))])
        for _ in range(int(dice.integers(2, 6))):
            for step in figure:
                add(pace, key + step)
                t += pace
            key += int(dice.integers(-4, 5)) * int(dice.random() < 0.6)
    elif kind == "groups":
        pace, short = dice.uniform(0.04, 0.13), dice.choice([1.0, dice.uniform(0.3, 0.8)])  # joined, or each cut short
        steps = [int(k) for k in dice.choice([-5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5], int(dice.integers(1, 6)))]
        for _ in range(int(dice.integers(3, 9))):
            for step in [0, *steps]:
                key = key + step if 55 <= key + step <= 96 else key - step
                add(max(0.03, pace * short), key)
                t += pace
            t += dice.uniform(0.15, 0.48)  # over 0.5 s a passage ends
            key = int(np.clip(key + dice.choice([-1, 1]) * dice.integers(0, 25), 55, 96))
            if dice.random() < 0.3:
                steps = [-k for k in steps]
    elif kind == "tremolo":
        pace = dice.uniform(0.05, 0.14)
        for _ in range(int(dice.integers(1, 5))):
            for _ in range(int(dice.integers(4, 16))):
                add(pace, key)
                t += pace
            key += int(dice.integers(-5, 6))
    else:
        few, wide = dice.random() < 0.3, dice.choice([1, 2, 5, 12])
        beat, short = dice.uniform(0.09, 0.3), dice.uniform(0.2, 0.7)  # often as even as a written figure is
        for _ in range(int(dice.integers(1, 4) if few else dice.integers(4, 20))):
            if few:
                beat, short = dice.uniform(0.09, 0.35), dice.uniform(0.2, 0.7)
            add(max(0.03, beat * short), key)
            t += beat
            key += int(dice.integers(-wide, wide + 1)) * int(dice.random() < 0.8)
    if kind != "strokes" and dice.random() < 0.5:
        add(dice.uniform(0.3, 1.5), key + int(dice.integers(-4, 5)))
    return np.array(out)


def placed(x, notes, free=0.3):
    """A detached stroke's pitch stands from the middle of the rest before it to the middle of the rest after: the finger is down before the bow."""
    x = x.copy()
    for i, (on, end, key) in enumerate(notes):
        before = on - notes[i - 1][1] if i else 0.1
        after = notes[i + 1][0] - end if i + 1 < len(notes) else 0.4
        if end - on < 0.2 and before > 0.03 and after > 0.03:
            here = slice(max(int(100 * (on - min(before, 0.2) / 2)), 0), int(100 * (end + min(after, 0.4) / 2)) + 1)
            x[here, 0] = key + np.clip(x[here, 0] - key, -free, free)
    return x


def landed(x, notes, dice, widths, quick=20, own=0.3):
    """The curves (50 steps a second) with the pitch of every quick note changing over at its border in as long as real players take, and not from middle to middle.
    `widths`: ms from 20 to 80 % of a step, one drawn for each border. After a rest the pitch stands from the rest on, whatever follows. Slower notes among themselves keep their slides."""
    x, fine = x.copy(), np.arange(len(x) * STEP * 10) + 0.5  # ms
    brief = lambda i: 0 <= i < len(notes) and notes[i][1] - notes[i][0] < quick
    for i, (on, off, key) in enumerate(notes):
        before = on - notes[i - 1][1] if i else 100
        after = notes[i + 1][0] - off if i + 1 < len(notes) else 100
        # Where this note's pitch holds: all a quick note, of a slow one only what lies next to a quick one.
        a = on if before < 3 else on - min(before, 20) / 2
        b = off + after if after < 3 else off + min(after, 40) / 2
        if not brief(i):
            head, tail = before < 3 and brief(i - 1), after < 3 and brief(i + 1)
            spans = [(a, a + 10)] * int(head) + [(b - 6, b)] * int(tail)
        else:
            spans = [(a, b)]
        for a, b in spans:
            a, b = max(round(a / STEP), 0), min(round(b / STEP), len(x))
            off_ = x[a:b, 0] - key
            x[a:b, 0] = key + np.where(np.abs(off_) < (own if brief(i) else 2 * own), off_, 0)
        if i and before < 3 and (brief(i) or brief(i - 1)) and (step := key - notes[i - 1][2]):
            wide, at = dice.choice(widths) / 0.6, 10 * on + 3 * np.clip(dice.normal(), -2, 2)
            course = np.clip((fine - at) / wide + 0.5, 0, 1).reshape(-1, STEP * 10).mean(1)
            here = slice(max(round(on / STEP) - 4, 0), round(on / STEP) + 4)
            hard = (np.arange(len(x)) >= round(on / STEP)).astype(float)
            x[here, 0] += step * (course - hard)[here]
    return x


def land(lessons, widths, out, seed):
    dice, widths, new = np.random.default_rng(int(seed)), np.load(widths), []
    for m in np.load(lessons).values():
        n = int(m[0, 0]) + 1
        new.append(np.concatenate([m[:n], landed(m[n:].astype(float), m[1:n].astype(float), dice, widths)]).astype(np.float32))
    np.savez(out, *new)
    print(len(new), "lines")


def plans(strokes, held, tremolos, out):
    from fast import level
    from near import measure
    from scipy.io import wavfile
    from scipy.ndimage import maximum_filter1d
    from scipy.signal import find_peaks
    from takes import pitch

    def sounds(folder):
        for f in sorted(Path(folder).glob("*.wav")):
            rate, x = wavfile.read(f)
            x = (x[:, 0] if x.ndim > 1 else x).astype(float) / (32768 if x.dtype == np.int16 else 2**31)
            yield x if rate == measure.RATE else np.interp(np.arange(0, len(x), rate / measure.RATE), np.arange(len(x)), x)

    def curves(x):
        """Level and brightness, over an edge that goes with the note's own pitch."""
        loud, _ = measure.level_and_bright(x)
        key, _ = pitch(x, loud, "violin")
        return measure.level_and_bright(x, np.full(len(loud), np.nanmedian(key[loud > loud.max() - 15])))

    usual = []
    for x in sounds(held):
        loud, bright = curves(x)
        usual.append(np.median(bright[loud > loud.max() - 10]))
    single, bows = [], []
    for x in sounds(strokes):
        loud, bright = curves(x)
        at = int(loud.argmax()) + np.arange(-6, 30)
        inside = np.clip(at, 0, len(loud) - 1)
        under = np.where((at >= 0) & (at < len(loud)), loud[inside] - loud.max(), -45.0)
        single.append(np.stack([under, np.clip(bright[inside] - np.median(usual), -15, 15)]))
    for x in sounds(tremolos):
        y = np.convolve(level(x), np.hanning(11)[1:-1] / np.hanning(11).sum(), "same")
        top = maximum_filter1d(y, 401)
        peaks = find_peaks(y, distance=16, prominence=2)[0]  # no faster than 25 strokes a second
        peaks = peaks[(y[peaks] > y.max() - 15) & (y[peaks] > top[peaks] - 12)]
        if len(peaks) < 6:
            continue
        slow = np.convolve(np.pad(y[peaks], 4, mode="edge"), np.ones(9) / 9, "valid")
        dip = [min(y[a], y[b]) - y[a:b].min() for a, b in zip(peaks, peaks[1:])]
        bows.append(np.stack([(y[peaks] - slow)[1:], np.clip(dip, 1, 14)], 1))
    np.savez(out, strokes=np.array(single), bows=np.concatenate(bows), ends=np.cumsum([len(b) for b in bows]))
    each = np.concatenate(bows)
    print(len(single), "strokes;", len(bows), "tremolos,", len(each), "strokes; dips", np.quantile(each[:, 1], [0.1, 0.5, 0.9]).round(1), "peaks uneven by", each[:, 0].std().round(1), "dB")


def lines(performer, real, out, count, seed, kind=None):
    import torch

    count, real = int(count), np.load(real)
    bows = np.split(real["bows"], real["ends"][:-1])
    torch.set_num_threads(4)
    width = len(knows(np.array([[0, 50, 60.0]]), 50, "violin", "normal")[0][0])
    net, dice, lessons = open_net(performer, width + (told := teach.width(performer, width)), "cpu"), np.random.default_rng(int(seed)), []
    for k in range(count):
        notes = line(dice, kind) * [100, 100, 1] + [LEAD, LEAD, 0]
        length = int(notes[-1, 1] + TAIL) // STEP * STEP
        score, now = knows(notes, length, "violin", "normal")
        flat = np.zeros(len(notes))
        score = np.concatenate([score, teach.asked(performer, notes, length, flat, wide=told)], 1)
        p = Phrase("made", "train", "made", k % 2, notes, score, now, None)
        own = min(perform(net, [p] * 16, 100 * k, 1.0, "cpu"), key=lambda x: stray(notes, x) + teach.astray(notes, x))
        own[:, 1] = np.maximum(own[:, 1], -30)
        mine = [[a / 100, b / 100, key] for a, b, key in notes]
        # What a rule changes is added in the performer's own steps, so that nothing else is worn down; the pitch again and again, for brief notes are two steps long.
        steps = lambda x: x.reshape(-1, STEP, 3).mean(1)
        for _ in range(6):
            x = frames(own)
            own = own + steps(section.drawn(x, mine, free=0.15) - x)
        x = frames(own)
        x = own + steps(placed(section.struck(section.bowed(x, mine, dice, plans=bows), mine, dice, plans=real["strokes"]), mine) - x)
        x[:, 1] = np.maximum(x[:, 1], -30)
        lessons.append(np.concatenate([[[len(notes), 0, 0]], notes, x]).astype(np.float32))
    np.savez(out, *lessons)
    print(count, "lines,", round(sum(len(m) for m in lessons) / 50 / 60, 1), "minutes")


def judge(performer, kept):
    """Brief notes on their pitch, tremolos' dips, single strokes' length: the lesson's own, and the performer's."""
    import torch

    torch.set_num_threads(4)
    width = len(knows(np.array([[0, 50, 60.0]]), 50, "violin", "normal")[0][0])
    net = open_net(performer, width + (told := teach.width(performer, width)), "cpu")
    found = {who: {"true": [], "dip": [], "wide": []} for who in ("rules", "network")}
    for k, m in enumerate(np.load(kept).values()):
        n = int(m[0, 0])
        notes, x = m[1 : n + 1].astype(float), m[n + 1 :]
        score, now = knows(notes, len(x) * STEP, "violin", "normal")
        none = np.zeros(n)
        score = np.concatenate([score, teach.asked(performer, notes, len(x) * STEP, none, wide=told)], 1)
        p = Phrase("made", "train", "made", k % 2, notes, score, now, None)
        y = min(perform(net, [p] * 16, 100 * k, 1.0, "cpu"), key=lambda y: stray(notes, y) + teach.astray(notes, y))
        for who, z in (("rules", x), ("network", y)):
            f, of = frames(z), found[who]
            for i, (on, off, key) in enumerate(notes):
                a, b = int(on + 0.35 * (off - on)), int(on + 0.8 * (off - on)) + 1
                if off - on < 13:
                    of["true"].append((off - on, abs(np.median(f[a:b, 0]) - key) < 0.5))
                after = notes[i + 1] if i + 1 < n else [off + 40, 0, 0]
                if after[2] == key and after[0] - off < 2 and max(off - on, after[1] - after[0]) < 14:
                    of["dip"].append(min(f[int(on) : int(off), 1].max(), f[int(off) : int(after[1]), 1].max()) - f[int(off) - 3 : int(off) + 4, 1].min())
                if off - on < 20 and after[0] - off > 3 and (not i or on - notes[i - 1][1] > 3):
                    piece = f[int(on) - 4 : int(min(after[0] - 1, off + 40)), 1]
                    of["wide"].append(10 * (piece > piece.max() - 6).sum())
    for who, of in found.items():
        long, true = np.array(of["true"], float).T
        print(who, "within 50 cents by length:", ", ".join(f"{a * 10}-{b * 10} ms {true[(long >= a) & (long < b)].mean():.0%}" for a, b in ((4, 5), (5, 6), (6, 7), (7, 9), (9, 13))))
        print(f"{who:8} {len(of['true'])} brief notes within 50 cents {true.mean():.0%}; {len(of['dip'])} dips {np.quantile(of['dip'], [0.1, 0.5, 0.9]).round(1)} dB; {len(of['wide'])} strokes over half their strength {np.quantile(of['wide'], [0.1, 0.5, 0.9]).round()} ms")


if __name__ == "__main__":
    {"plans": plans, "lines": lines, "land": land, "judge": judge}[sys.argv[1]](*sys.argv[2:])
