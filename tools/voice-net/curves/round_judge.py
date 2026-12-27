"""Judges the singers' performer without changed copies by the rule written before it (`../singer/README.md`, "One more performer").

    round_judge.py OLD_RUN OLD_SHARED SHARED WORDS RUN... [--part val]      2 to 6 for each run; 1 is `judge.py --words` with 24 draws

True: of the breaths of `test`, the truest of four draws, four times over: the share of notes whose middle lies within 50 cents.
Loud: each note told -8, 0, or 8 dB by lot, one draw, nothing after it; how far each of 0.15 s and more lies from what it was told, over the singer's own loudness at its key.
Short: told all; the breaths' middle loudness against the real takes'.
Swells: what `swells` says; under a held note as it is told, from the note's beginning to its end (`marks.leaning`).
"""

import argparse

import numpy as np
import torch

from breath import stray
from judge import crowd, open_net, perform
from marks import LOUD, course, leaning, line, measured
from marks import told as marked
from phrases import MANNERS, STEP, Phrase, load
from singers import MARKS, OWN, WORDS, by_key
from singers import load as lessons

ASKED, BOUND, TRUE = (-8, 0, 8), 1.7, 96.7  # %: today's of four draws
SHORT, NEAR = 150, 1.5  # hundredths of a second, dB
SWELL = 6  # dB


def told(text, holds):
    print(text, "HOLDS" if holds else "FAILS", flush=True)


def cents(p, x):
    """How far each note's middle lies off, semitones, as `breath.stray` reads it."""
    t = np.arange(len(x)) * STEP + (STEP - 1) / 2
    out = []
    for on, end, key in p.notes:
        a, b = np.searchsorted(t, [on + 0.35 * (end - on), on + 0.8 * (end - on)])
        out.append(abs(float(np.median(x[a : max(b, a + 1), 0])) - key))
    return out


def true(net, some, draws, turns=4):
    each = []
    for turn in range(turns):
        tries = [perform(net, some, 100000 * turn + 1000 * k + 7, 1.0, "cuda") for k in range(draws)]
        for n, p in enumerate(some):
            each += cents(p, min((x[n] for x in tries), key=lambda x: stray(p.notes, x)))
    return float(np.mean(np.array(each) <= 0.5))


def loud(net, some, usual):
    dice = np.random.default_rng(5)
    asked = [dice.choice(ASKED, len(p.notes)).astype(float) for p in some]
    new = []
    for p, marks in zip(some, asked):
        row = marked(p.notes, len(p.now) * STEP, marks, 0 * marks, 0 * marks, wide=MARKS, printed=marks > np.inf)
        row[:, 8:] = 0
        score, first = p.score.copy(), p.score.shape[1] - MARKS - OWN - WORDS
        score[:, first : first + MARKS] = row
        new.append(Phrase(p.id, p.part, p.group, p.singer, p.notes, score, p.now, None))
    off = {a: [] for a in ASKED}
    for p, marks, x in zip(new, asked, perform(net, new, 3, 1.0, "cuda")):
        got = measured(p.notes, x[:, 1] + course(p.notes, marks, len(x), 50))[0] - LOUD - usual[p.singer](p.notes[:, 2])
        for a, g, long in zip(marks, got, p.notes[:, 1] - p.notes[:, 0]):
            if long >= 15:
                off[a].append(g - a)
    return {a: np.array(x) for a, x in off.items()}


def short(net, some):
    """How far the middle loudness of the short breaths lies from the real takes', dB, eight draws of each."""
    some = [p for p in some if p.notes[-1, 1] - p.notes[0, 0] < SHORT]

    def middle(p, x):
        t = np.arange(len(x)) * STEP + (STEP - 1) / 2
        return np.median(x[np.any([(t >= a) & (t < b) for a, b, _ in p.notes], 0), 1])

    return len(some), np.array([middle(p, x + p.laid) - middle(p, p.curves + p.laid) for k in range(8) for p, x in zip(some, perform(net, some, 1000 * k + 7, 1.0, "cuda"))])


def swells(net, some, old, before):
    """What a score prints inside a breath: a swell of 6 dB over its notes, and one under a held note, each less the same draw told no swell; and how lively a breath told flat is, beside today's."""
    waving = [p for p in some if p.score[0, -MARKS - OWN - WORDS - len(MANNERS)] == 0]

    def told_so(p, loud_, rise):
        row = marked(p.notes, len(p.now) * STEP, loud_, 0 * rise, 0 * rise, wide=MARKS, printed=rise != 0)
        row[:, 8:] = 0
        score, first = p.score.copy(), p.score.shape[1] - MARKS - OWN - WORDS
        score[:, first : first + MARKS] = row
        return Phrase(p.id, p.part, p.group, p.singer, p.notes, score, p.now, None)

    long_only = lambda p, rise: rise * (p.notes[:, 1] - p.notes[:, 0] >= 100)  # a shorter note's rise is neither told nor laid on

    def sing(which, how):
        out = []
        for k in range(4):
            new = [told_so(p, *how(p)) for p in which]
            out += [np.concatenate([x[:, :1], x[:, 1:2] + course(p.notes, how(p)[0], len(x), 50, inside=line(p.notes, long_only(p, how(p)[1])))[:, None], x[:, 2:]], 1) for p, x in zip(which, perform(net, new, 1000 * k + 5, 1.0, "cuda"))]
        return out

    none = lambda p: (0 * p.notes[:, 0], 0 * p.notes[:, 0])
    phrases_ = [p for p in some if len(p.notes) >= 4 and p.notes[-1, 1] - p.notes[0, 0] >= 200]

    def over(p):
        long = p.notes[-1, 1] - p.notes[0, 0]
        return SWELL * ((p.notes[:, 0] + p.notes[:, 1]) / 2 - p.notes[0, 0]) / long, SWELL * (p.notes[:, 1] - p.notes[:, 0]) / long

    came = []
    for p, a, b in zip(phrases_ * 4, sing(phrases_, over), sing(phrases_, none)):
        x, y = over(p)[0], measured(p.notes, a[:, 1])[0] - measured(p.notes, b[:, 1])[0]
        came.append(SWELL * np.polyfit(x, y, 1)[0])
    held = [p for p in some if (p.notes[:, 1] - p.notes[:, 0]).max() >= 150]
    under = lambda p: (0 * p.notes[:, 0], SWELL * (p.notes[:, 1] - p.notes[:, 0] >= 150))
    rose = np.concatenate([(leaning(p.notes, a[:, 1]) - leaning(p.notes, b[:, 1]))[p.notes[:, 1] - p.notes[:, 0] >= 150] for p, a, b in zip(held * 4, sing(held, under), sing(held, none))])
    for what, x in ((f"a swell of {SWELL} dB over the notes of {len(phrases_)} breaths", np.array(came)), (f"one under {len(rose) // 4} held notes", rose)):
        told(f"   5. {what} comes out as {np.median(x):.1f} dB in the middle ({np.quantile(x, 0.1):.1f}..{np.quantile(x, 0.9):.1f}), 4 to 8:", 4 <= np.median(x) <= 8)
    free = [p for p in before if p.score[0, -len(MANNERS)] == 0]
    was, now = crowd(free * 4, [x for k in range(4) for x in perform(old, free, 1000 * k + 5, 1.0, "cuda")]), crowd(waving * 4, sing(waving, none))
    lively = {k: (float(np.median(was[k])), float(np.median(now[k]))) for k in ("level swing", "level drift")}
    told("   6. told no swell: " + ", ".join(f"{k} {b:.2f} dB, today's {a:.2f}" for k, (a, b) in lively.items()) + ", at least nine tenths of today's:", all(b >= 0.9 * a for a, b in lively.values()))


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--part", default="test")
    for name in ("old", "old_shared", "shared", "words"):
        ask.add_argument(name)
    ask.add_argument("runs", nargs="+")
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(0.12)
    some, usual = lessons(ask.shared, {ask.part}, ask.words), by_key(ask.shared, "")
    before = load(ask.old_shared, {ask.part})
    old = open_net(ask.old, before[0].score.shape[1], "cuda")
    for run in ask.runs:
        net = open_net(run, some[0].score.shape[1], "cuda")
        now = 100 * true(net, some, 4)
        told(f"{run}: 2. within 50 cents, the truest of 4: {now:.1f} %, at least {TRUE}:", round(now, 1) >= TRUE)
        off = loud(net, some, usual)
        far = {a: float(np.abs(x).mean()) for a, x in off.items()}
        told("   3. told " + ", ".join(f"{a:+d} dB: off {far[a]:.2f} in the mean (leaning {off[a].mean():+.2f}, {len(off[a])} notes)" for a in ASKED) + f", each at most {BOUND}:", max(far.values()) <= BOUND)
        count, x = short(net, some)
        told(f"   4. {count} breaths under {SHORT / 100} s: off {np.abs(x).mean():.2f} dB in the mean (leaning {x.mean():+.2f}), at most {NEAR}:", np.abs(x).mean() <= NEAR)
        swells(net, some, old, before)


if __name__ == "__main__":
    main()
