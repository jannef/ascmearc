"""Lessons with quick notes, repeats, rests, and leaps, which the recordings hardly have: put together out of real playing, no performer needed.

    FAMILY=winds LOUD=1 REACH=24 quick.py make SHARED OUT.npz COUNT SEED        `teach.py` mixes them in (MADE=OUT.npz SHARE=0.5)
    FAMILY=winds LOUD=1 REACH=24 quick.py look OUT.npz                          what they teach: gaps, notes off the key

Everything a line has was played by its own player, or by another of the same instrument, or else of the family, whoever has it: how the loudness and the brightness dip where a note is struck again or the next one
follows, how long the pitch takes to change over, how a note begins and ends beside a rest, how a held one moves (a flute's vibrato comes in this way). In quick notes a border is pressed together in time until it fits
between the notes' middles, its depth kept. Nobody here has heard how players do that at 0.15 s a note and faster: there these lessons are a guess.
The curves are `teach.py`'s: departures from the dynamic told, with what is usual at each key for the player.
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import teach  # noqa: E402
from phrases import FLOOR, LEAD, STEP, TAIL, load  # noqa: E402

SIDE = 6  # steps of a border's side
RANGE = {"clarinet": (49, 92), "flute": (60, 97), "piccolo": (74, 103), "oboe": (58, 91), "english_horn": (52, 81), "bassoon": (34, 72)}
RANGE |= {"baritone": (40, 70), "horn": (36, 77), "flugelhorn": (52, 80), "trumpet": (52, 84), "trombone": (38, 72), "tuba": (26, 60)}
MOST = {"clarinet": 3, "flute": 3, "horn": 3, "trumpet": 2, "trombone": 2, "tuba": 2}  # how often an instrument comes, the others once
SCALES = ([2, 2, 1, 2, 2, 2, 1], [2, 1, 2, 2, 1, 3, 1], [4, 3, 5], [3, 4, 5], [3, 3, 3, 3], [1] * 12)


def pieces(phrases):
    """What the lessons have to take from: each player's and each instrument's borders, starts, ends, held stretches; and what is usual at a key."""
    have, usual = {}, {}
    rows = {}
    for p in phrases:
        kind = int(p.score[0, -len(teach.phrases.MANNERS) - len(teach.KINDS) : -len(teach.phrases.MANNERS)].argmax())
        s = p.notes[:, :2] / STEP
        for (a, b), key in zip(s, p.notes[:, 2]):
            u = slice(int(a + 0.3 * (b - a)), int(a + 0.8 * (b - a)) + 1)
            if b - a >= 8 and len(p.curves[u]):
                rows.setdefault((p.singer, kind), []).append([key, *np.median(p.curves[u, 1:], 0)])
    for who, got in rows.items():
        got = np.array(got)
        fine = got[got[:, 1] > -20]
        fit = [np.polyfit((fine[:, 0] - 60) / 12, fine[:, c], 1 if np.ptp(fine[:, 0]) < 14 else 2) for c in (1, 2)]
        rest = np.stack([fine[:, c] - np.polyval(f, (fine[:, 0] - 60) / 12) for c, f in zip((1, 2), fit)], 1)
        usual[who] = fit, fine[:, 0].min(), fine[:, 0].max(), 1.48 * np.median(np.abs(np.diff(rest, axis=0)), 0) / 2**0.5
    put = lambda what, p, kind, x: [have.setdefault((what, *w), []).append(x) for w in ((p.singer, kind), (None, kind), (None, None))]
    for p in phrases:
        kind = int(p.score[0, -len(teach.phrases.MANNERS) - len(teach.KINDS) : -len(teach.phrases.MANNERS)].argmax())
        x, n, size = p.curves, p.notes, len(p.curves)
        middle = lambda i: np.median(x[int((n[i, 0] + 0.3 * (n[i, 1] - n[i, 0])) / STEP) : int((n[i, 0] + 0.8 * (n[i, 1] - n[i, 0])) / STEP) + 1], 0)
        for i in range(len(n)):
            on, off = round(n[i, 0] / STEP), round(n[i, 1] / STEP)
            if off - on < 8 or off > size or (own := middle(i))[1] < -20:
                continue
            if off - on >= 30:
                held = x[on + 7 : off - 6] - own
                if np.abs(held[:, 0]).max() < 0.6 and held[:, 1].min() > -6:
                    put("held", p, kind, held)
            if on >= 5 and (i == 0 or n[i, 0] - n[i - 1, 1] >= 15):
                shape = x[on - 5 : on + SIDE + 1] - own
                put("start", p, kind, np.where(x[on - 5 : on + SIDE + 1, 1:2] <= FLOOR + 1, [0, FLOOR, 0], shape * [0, 1, 1]))
            if (i == len(n) - 1 or n[i + 1, 0] - n[i, 1] >= 15) and off + 6 <= size:
                shape = x[off - SIDE : off + 6] - own
                put("end", p, kind, np.where(x[off - SIDE : off + 6, 1:2] <= FLOOR + 1, [0, FLOOR, 0], shape * [0, 1, 1]))
            if i + 1 < len(n) and n[i + 1, 0] - n[i, 1] < 6:
                at, end = round(n[i + 1, 0] / STEP), round(n[i + 1, 1] / STEP)
                if end - at < 8 or at + SIDE + 1 > size or at < SIDE or (next_ := middle(i + 1))[1] < -20:
                    continue
                here = x[at - SIDE : at + SIDE + 1]
                line = np.linspace(0, 1, 2 * SIDE + 1)[:, None]
                shape = here - (own + (next_ - own) * line)
                step = n[i + 1, 2] - n[i, 2]
                if step == 0:
                    if (n[i + 1, 1] - n[i + 1, 0]) <= 60 and shape[:, 1].min() < -3:  # struck again, and heard to be
                        put("again", p, kind, np.stack([here[:, 0] - own[0], shape[:, 1], shape[:, 2]], 1))
                elif abs(step) >= 2:
                    course = np.clip((here[:, 0] - own[0]) / (next_[0] - own[0]), 0, 1)
                    if course[0] < 0.1 and course[-1] > 0.9:
                        put("next", p, kind, np.stack([course, shape[:, 1], shape[:, 2]], 1))
    return have, usual


def line(dice, low, high):
    """Notes in seconds (on, off, key): a run, a broken chord or figure over and over, one note struck again and again, short ones with rests, or groups with a rest and a leap between; often ordinary notes about them."""
    out, t, key = [], 0.0, int(dice.integers(low + 5, high - 4))
    kind = dice.choice(["run", "figure", "again", "short", "groups"], p=[0.2, 0.2, 0.3, 0.15, 0.15])
    inside = lambda k: int(np.clip(k, low, high))
    pace = lambda least, most: float(np.exp(dice.uniform(np.log(least), np.log(most))))

    def add(long, k, sounds=1.0):
        nonlocal t
        out.append([t, t + max(0.03, long * sounds), inside(k)])
        t += long

    if dice.random() < 0.5:
        add(dice.uniform(0.2, 1.2), key)
    if kind == "run":
        beat, scale, way, at = pace(0.05, 0.25), SCALES[dice.integers(len(SCALES))], dice.choice([-1, 1]), int(dice.integers(7))
        for _ in range(int(dice.integers(5, 24))):
            way = -way if dice.random() < 0.12 or not low + 4 < key < high - 4 else way
            key, at = key + way * scale[at % len(scale)], at + way
            add(beat, key)
    elif kind == "figure":
        beat, wide = pace(0.06, 0.3), dice.choice([5, 9, 16])
        figure = [0, *dice.integers(-wide, wide + 1, int(dice.integers(1, 7)))]
        for _ in range(int(dice.integers(2, 6))):
            for step in figure:
                add(beat, key + step)
            key = inside(key + int(dice.integers(-4, 5)) * int(dice.random() < 0.6))
    elif kind == "again":
        beat = pace(0.07, 0.35)
        rhythm = [1.0] if dice.random() < 0.6 else [[2.0, 1.0, 1.0], [3.0, 1.0], [2.0, 1.0]][dice.integers(3)]
        for _ in range(int(dice.integers(1, 5))):
            for i in range(int(dice.integers(3, 12))):
                add(beat * rhythm[i % len(rhythm)], key)
            key = inside(key + int(dice.integers(-7, 8)))
    elif kind == "short":
        beat, sounds, wide = pace(0.12, 0.5), dice.uniform(0.25, 0.7), dice.choice([1, 2, 5, 12])
        for _ in range(int(dice.integers(3, 16))):
            add(beat, key, sounds)
            key = inside(key + int(dice.integers(-wide, wide + 1)) * int(dice.random() < 0.7))
    else:
        beat = pace(0.05, 0.25)
        steps = [int(k) for k in dice.integers(-5, 6, int(dice.integers(1, 6)))]
        for _ in range(int(dice.integers(3, 8))):
            for step in [0, *steps]:
                key = inside(key + step)
                add(beat, key)
            t += dice.uniform(0.15, 0.48) * int(dice.random() < 0.8)
            key = inside(key + dice.choice([-1, 1]) * int(dice.integers(0, 25)))
    if dice.random() < 0.5:
        add(dice.uniform(0.3, 1.5), key + int(dice.integers(-4, 5)))
    return np.array(out)


def play(notes, player, kind, have, usual, dice, given=None):
    """The curves of the notes (frames), out of real pieces. `given`: for the notes it names, the way the pitch takes to the next one (`moved.py`)."""

    def draw(what):
        for who in ((player, kind), (None, kind), (None, None)):
            if len(some := have.get((what, *who), [])) >= 8:
                return some[dice.integers(len(some))]
        raise SystemExit(f"nobody has {what}")

    fit, low, high, spread = usual[player, kind]
    count = int(notes[-1, 1] + TAIL) // STEP
    s = np.round(notes[:, :2] / STEP).astype(int)
    s[:, 1] = np.maximum(s[:, 1], s[:, 0] + 1)
    own = np.stack([notes[:, 2], *(np.polyval(f, (np.clip(notes[:, 2], low, high) - 60) / 12) for f in fit)], 1)
    own[:, 1:] += np.clip(dice.normal(0, 1, (len(notes), 2)), -2, 2) * np.minimum(spread, 2)
    x = np.zeros((count, 3))
    border = lambda i: 0 <= i < len(notes) - 1 and notes[i + 1, 0] - notes[i, 1] < 15
    for i, (on, off) in enumerate(s):  # the held middles
        a, b = 0 if i == 0 else on if border(i - 1) else (s[i - 1, 1] + 6 if s[i - 1, 1] + 6 < on else on), min(s[i + 1, 0] if border(i) else off + 6, count)
        a = max(a, 0)
        held = draw("held")
        need = max(b - a, 1)
        held = np.concatenate([held, held[::-1]] * (need // len(held) // 2 + 1))
        first = dice.integers(0, len(held) - need + 1)
        x[a:b] = own[i] + held[first : first + need][: b - a]
    fits = lambda shape, at: np.stack([np.interp(at, np.arange(len(shape)), c) for c in shape.T], 1)
    more = np.zeros((count, 2))
    for i in range(len(notes)):
        on, off = s[i]
        half = max((off - on) / 2, 0.5)
        if not border(i - 1):  # from a rest
            shape = draw("start")  # 5 steps before the note to SIDE after
            t = np.arange(max(on - 5, 0), min(int(on + half) + 1, count))
            at = np.where(t < on, t - on, (t - on) * max(1, SIDE / half)) + 5
            more[t] += fits(shape, at)[:, 1:]
            back = np.arange(0 if i == 0 else min(s[i - 1, 1] + 6, on), max(on - 5, 0))
            more[back, 0] = FLOOR
        if border(i):
            step = notes[i + 1, 2] - notes[i, 2]
            shape, at_ = draw("again" if step == 0 else "next"), s[i + 1, 0]
            if step and given and i in given:
                shape = np.column_stack([given[i], shape[:, 1:]])
            after = max((s[i + 1, 1] - at_) / 2, 0.5)
            before = max((at_ - on) / 2, 0.5)
            t = np.arange(max(int(np.ceil(at_ - min(before, SIDE))), 0), min(int(at_ + min(after, SIDE)) + 1, count))
            far = (t - at_) * np.where(t < at_, max(1, SIDE / before), max(1, SIDE / after))
            got = fits(shape, far + SIDE)
            more[t] += got[:, 1:]
            if step:
                x[t, 0] += (got[:, 0] - (t >= at_)) * step
            else:
                x[t, 0] = notes[i, 2] + got[:, 0]
        else:
            shape = draw("end")
            t = np.arange(max(int(np.ceil(off - half)), 0), min(off + 6, count))
            at = np.where(t < off, (t - off) * max(1, SIDE / half), t - off) + SIDE
            more[t] += fits(shape, at)[:, 1:]
            more[off + 6 : (s[i + 1, 0] - 5 if i + 1 < len(notes) else count), 0] = FLOOR
    x[:, 1:] += more
    x[:, 1] = np.maximum(x[:, 1], FLOOR)
    x[:, 2] = np.clip(x[:, 2], -25, 15)
    return x.astype(np.float32)


def make(shared, out, count, seed):
    dice = np.random.default_rng(int(seed))
    have, usual = pieces(load(shared, {"train"}))
    for k in sorted({w[2] for w in have if w[1] is None and w[2] is not None}):
        print(teach.KINDS[k], {w: len(have.get((w, None, k), [])) for w in ("again", "next", "start", "end", "held")})
    kinds = sorted({k for _, k in usual})
    often = np.array([MOST.get(teach.KINDS[k], 1) for k in kinds], float)
    new = []
    for _ in range(int(count)):
        kind = int(dice.choice(kinds, p=often / often.sum()))
        players = sorted(p for p, k in usual if k == kind)
        player = int(dice.choice(players))
        notes = line(dice, *RANGE[teach.KINDS[kind]])
        notes[:, :2] = notes[:, :2] * 100 + LEAD
        mark = np.full(len(notes), dice.uniform(-13, 14))
        if dice.random() < 0.4:  # another dynamic from some note on
            mark[dice.integers(len(notes)) :] = dice.uniform(-13, 14)
        x = play(notes, player, kind, have, usual, dice)
        new.append(np.concatenate([[[len(notes), player, kind]], notes, np.stack([mark] * 3, 1), x]).astype(np.float32))
    np.savez(out, *new)


def look(path):
    from collections import defaultdict

    off, gap = defaultdict(list), defaultdict(list)
    for m in np.load(path).values():
        n, kind = int(m[0, 0]), teach.KINDS[int(m[0, 2])]
        notes, x = m[1 : n + 1].astype(float), m[2 * n + 1 :]
        t = np.arange(2 * len(x)) / 2 - 0.25
        x = np.stack([np.interp(t, np.arange(len(x)), c) for c in x.T], 1)
        far = lambda a, b: slice(int(a + 0.35 * (b - a)), int(a + 0.8 * (b - a)) + 2)
        for i, (a, b, k) in enumerate(notes):
            off[kind, 0 if b - a < 12 else 1 if b - a < 25 else 2].append(abs(np.median(x[far(a, b), 0]) - k))
            if i and notes[i - 1, 2] == k and a - notes[i - 1, 1] < 15 and b - a < 30:
                near = x[int(a) - 6 : int(a) + 7, 1]
                top = max(np.median(x[far(a, b), 1]), np.median(x[far(*notes[i - 1, :2]), 1]))
                gap[kind, 0 if b - a < 15 else 1].append((top - near.min(), 10 * (near.argmin() - 6)))
    for k, v in sorted(off.items()):
        v = np.array(v)
        print(k[0].ljust(13), ["under .12 s", ".12 to .25", ".25 and up"][k[1]].ljust(12), f"{len(v):5} notes: over 0.3 {np.mean(v > 0.3):.1%}, over 0.5 {np.mean(v > 0.5):.1%}")
    for k, v in sorted(gap.items()):
        v = np.array(v)
        print("again", k[0].ljust(13), ["under .15 s", ".15 to .3"][k[1]], f"{len(v):5}: gap {np.quantile(v[:, 0], 0.25):.0f} {np.median(v[:, 0]):.0f} {np.quantile(v[:, 0], 0.75):.0f} dB, under 3 dB {np.mean(v[:, 0] < 3):.0%}, lowest at {np.median(v[:, 1]):+.0f} ms")


if __name__ == "__main__":
    {"make": make, "look": look}[sys.argv[1]](*sys.argv[2:])
