"""A section of few: one part of one of our pieces played by several players of the network.

    section.py notes DUMP CHANNEL FROM TO OUT.json              `cargo xtask music PIECE --dump`; FROM, TO in whole notes
    section.py sing NOTES.json CHECKPOINT-rest.pt MATERIAL.pt PERFORMER FOLDER [--players 12] [--share 1.0] [--seed 1]     FOLDER/K.npy, and curves
    section.py many NOTES.json FOLDER...                        `many.py`'s numbers for 1 to 6 of them, with doubles
    section.py mix FIRSTS.json STEMS OUT NAME PLAYERS DOUBLES FIRSTS_FOLDER:PAN SECONDS_FOLDER:PAN
                                                                STEMS/without.wav and alone.wav: the orchestra without them, and today's violins
"""

import json
import os
import re
import sys
from fractions import Fraction
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "curves")]
RATE = 44100
LOUD = 4.0  # dB: where the score's loudest stands over the player's usual; a guess, never measured
LEAD, REST = 0.5, 0.8  # seconds before the first note and after the last
# How much of the second player each of a section has: nobody is the double of one real player. A seventh player is the first again, with chances of its own.
PLACES = [0.2, 0.8, 0.5, 0.35, 0.65, 0.27]
# One violist was recorded: each leans to a cellist or a violinist, by this much. Measured and refused (README.md): the game's violas stay on their patches.
VIOLAS = [("ci", 0.2), ("v1", 0.2), ("cp", 0.27), ("v2", 0.27), ("ci", 0.35), ("v1", 0.35)]
SIZES = [1.0, 0.99, 1.01, 0.985, 1.015, 0.995]  # their instruments' bodies


def swelling(lanes, seconds, on, off, least=0.5):
    """What `marks.course` takes as a note's `inside`: how the lane goes on over the note `on` to `off` (whole notes) from where it stands at its beginning; None where it stays
    within `least` dB. `lanes`: [from, to, dB, dB]..., in order; `seconds`: a place's time."""
    found = []
    for a, b, u, v in lanes:
        if a < off and b > on and b > a:
            for at in (max(a, on), min(b, off)):
                found.append([seconds(at) - seconds(on), u + (v - u) * (at - a) / (b - a)])
    if not found or max(abs(v - found[0][1]) for _, v in found) < least:
        return None
    return [[round(t, 4), round(v - found[0][1], 3)] for t, v in found]


def upper(swell, long):
    """By how much a note's upper quarter lies over its beginning, by the course written over it; 0 without one."""
    return float(np.quantile(np.interp(np.linspace(0, long, 40), *zip(*swell)), 0.75)) if swell else 0.0


def notes(dump, channel, begin, end, out):
    tempo, found, lanes = [], [], []
    number = lambda text: float(Fraction(text))
    for line in open(dump):
        w = line.split()
        if w[:1] == ["tempo"]:
            tempo.append((number(w[1]), number(w[3])))
        elif w[:1] == ["note"] and w[4] == f"ch{channel}":
            on, length = number(w[2]), number(w[3][1:])
            found.append([on, on + length, float(w[6]), float(w[7])])
        elif w[:2] == ["channel", str(channel)]:
            whole = float(w[w.index("gain") + 1])
        elif w[:3] == ["lane", f"ch{channel}", "gain"]:
            lanes.append((number(w[3]), number(w[4][2:]), float(w[5]), float(w[7])))

    def seconds(at):
        done = 0.0
        for (a, period), after in zip(tempo, [t for t, _ in tempo[1:]] + [1e9]):
            done += max(min(at, after) - a, 0) * period
        return done

    def lane(at):
        return next((u + (v - u) * (at - a) / (b - a) for a, b, u, v in lanes if a <= at < b), 0.0)

    first = seconds(float(begin))
    kept = [[seconds(a) - first, seconds(b) - first, key, gain + lane(a), swelling(lanes, seconds, a, b)] for a, b, key, gain in found if float(begin) <= a < float(end)]
    json.dump({"begin": first, "top": whole + max(n[3] for n in kept), "notes": kept}, open(out, "w"))
    print(len(kept), "notes,", round(kept[-1][1], 1), "s from", round(first, 2), "keys", min(n[2] for n in kept), "to", max(n[2] for n in kept))


def drawn(x, notes, free=0.3, rounds=3):
    """Pitch curves with every note's middle brought to within `free` semitones of the score, straight between the
    notes' middles, so that slides and vibrato stay. A player lands a fast note; the performer often does not."""
    x, t = x.copy(), np.arange(len(x)) / 100
    notes = np.array(notes)
    for _ in range(rounds):
        off = []
        for on, end, key in notes:
            a, b = np.searchsorted(t, [on + 0.35 * (end - on), on + 0.8 * (end - on)])
            off.append(np.median(x[a : max(b, a + 1), 0]) - key)
        off = np.array(off)
        x[:, 0] -= np.interp(t, notes[:, :2].mean(1), off - np.clip(off, -free, free))
    return x


GAME = 4  # draws of the performer, the truest of which is played, as in the game; `DRAWS=16` for what was judged so
ALONE = 10.0  # dB: how far a long note's slow course swings, by a soloist (`teach.STEADY`: held as a section)
USUAL = 3.0  # dB: the performer's middle note, its upper quarter


def levelled(x, notes, slope, free=2.0, rounds=3):
    """Every note's upper quarter brought to within `free` dB of the performer's usual one, straight from note to note: the performer was
    taught by soloists and swells by 5 dB from note to note, as if the marks were its own to make; ours are written."""
    x, t = x.copy(), np.arange(len(x)) / 100
    middles = [(on + end) / 2 for on, end, *_ in notes]
    for _ in range(rounds):
        by = []
        for on, end, *_ in notes:
            a, b = np.searchsorted(t, [on, end])
            off = np.quantile(x[a : max(b, a + 1), 1], 0.75) - USUAL
            by.append(np.clip(off, -free, free) - off)
        more = np.interp(t, middles, by)
        x[:, 1] += np.where(x[:, 1] > -40, more, 0)
        x[:, 2] += slope * more
    return x


def marked(level, notes, marks, free=1.0, far=30.0, rounds=3, glide=0.12):
    """What brings the asked loudness (100 a second) to within `free` dB of every note's mark, read as the ear reads the sound: the upper
    quarter of tenths of a second, a brief note's loudest. The last rule, for the others move it. A note's own course stays: what is added is one
    number over all of it but `glide` s at either side, where it goes straight to the next one's."""
    t, tenth = np.arange(len(level)) / 100, 10
    at, whose = [], []
    for i, (on, end, *_) in enumerate(notes):
        inner = [on + glide, end - glide] if end - on > 4 * glide else [(on + end) / 2]
        at, whose = at + inner, whose + [i] * len(inner)
    by, more = np.zeros(len(notes)), 0
    for _ in range(rounds):
        power = np.concatenate([[0], np.cumsum(10 ** ((level + more) / 10))])
        for i, ((on, end, *_), mark) in enumerate(zip(notes, marks)):
            a, b = int(100 * on), min(int(100 * (end + 0.05)), len(level))
            wide = min(tenth, b - a)
            tenths = (power[a + wide : b + 1] - power[a : b + 1 - wide]) / wide
            off = 10 * np.log10(np.quantile(tenths, 0.75 if b - a > 3 * tenth else 1) + 1e-10) - mark
            by[i] = np.clip(by[i] + np.clip(off, -free, free) - off, -far, far)
        more = np.interp(t, at, by[whose])
    return more


def held(x, notes, slope, free=3.9, long=1.0, wide=41, tint=5.0):
    """Long notes as a section holds them: their slow swelling and sagging strays `free` dB at most from the player's middle, as in
    the steadiest quarter of real violinists' long notes. Alone a player goes much farther (the middle one 10 dB from end to end), and so does the performer.
    Their brightness strays `tint` dB at most from the note's own middle: it sank by 30 dB over a held low G, and the tone with it."""
    x, t = x.copy(), np.arange(len(x))
    bell = np.hanning(wide + 2)[1:-1] / np.hanning(wide + 2).sum()
    spans = [(int(100 * on), int(100 * end)) for on, end, *_ in notes]
    sounding = np.concatenate([x[a:b, 1] for a, b in spans])
    middle, at, by, tints = np.median(sounding), [0], [0.0], [0.0]
    for a, b in spans:
        if b - a < 100 * long:
            continue
        slow = np.convolve(np.pad(x[a:b, 1], wide // 2, mode="edge"), bell, "valid") - middle
        inner = slice(15, b - a - 15)  # the note's own beginning and end stay
        at += t[a:b][inner].tolist()
        louder = np.clip(slow, -free, free) - slow
        by += louder[inner].tolist()
        tone = np.convolve(np.pad(x[a:b, 2] + slope * louder, wide // 2, mode="edge"), bell, "valid")
        tone -= np.median(tone)
        tints += (np.clip(tone, -tint, tint) - tone)[inner].tolist()
    more = np.interp(t, at, by)
    x[:, 1] += more
    x[:, 2] += slope * more + np.interp(t, at, tints)
    return x


def placed(notes, dice, spread=0.03, hold=1.0, own=0.005):
    """A player's own moments: before or behind the others by `spread` s, a lead that changes within `hold` s, and
    `own` of unevenness (`spread` after the singers' measured one at changes of note, the other two guesses). Drawn anew for each note, as for singers, it would tear a fast passage apart."""
    out, lead, last = [list(n) for n in notes], dice.normal(), notes[0][0]
    for i, (on, end, *_) in enumerate(notes):
        keep = np.exp(-(on - last) / hold)
        lead, last = keep * lead + np.sqrt(1 - keep**2) * dice.normal(), on
        room = (end - on) / 4
        at = on + float(np.clip(spread * np.clip(lead, -2, 2), -room, room) + own * np.clip(dice.normal(), -2, 2))
        tied = i > 0 and abs(notes[i - 1][1] - on) < 0.02
        out[i][0] = at
        if tied:
            out[i - 1][1] = at
    return [tuple(n) for n in out]


def bowed(x, notes, dice, depth=(4.5, 8.5), brief=0.2, plans=None):
    """Brief strokes on one pitch: between two the level dips as deep as in real players' tremolo, and none is lost.
    `plans`: real tremolos, [peak against its own middle, dip under it] stroke by stroke, one drawn for each run."""
    x, t = x.copy(), np.arange(len(x)) / 100
    again = lambda i: 0 < i < len(notes) and notes[i][2] == notes[i - 1][2] and notes[i][0] - notes[i - 1][1] < 0.02 and max(notes[k][1] - notes[k][0] for k in (i, i - 1)) < brief
    for i in range(len(notes)):
        if not again(i) or again(i - 1):
            continue
        j = i
        while again(j):
            j += 1
        run = notes[i - 1 : j]  # the first stroke to the last
        a, b = np.searchsorted(t, [run[0][0], run[-1][1]])
        middles = [(on + end) / 2 for on, end, *_ in run]
        tops = [x[np.searchsorted(t, on) : np.searchsorted(t, end), 1].max() for on, end, *_ in run]
        low = np.zeros(b - a)
        depths = dice.uniform(*depth, len(run))
        if plans is not None:
            plan = plans[dice.integers(len(plans))]
            plan = plan[(np.arange(len(run)) + dice.integers(len(plan))) % len(plan)]
            tops, depths = np.median(tops) + plan[:, 0], plan[:, 1]
        for (on, end, *_), before, deep in zip(run[1:], run, depths):
            half = min(end - on, before[1] - before[0]) / 2
            near = np.clip(np.abs(t[a:b] - on) / half, 0, 1)
            low = np.maximum(low, deep * (0.5 + 0.5 * np.cos(np.pi * near)))
        c = np.searchsorted(t, middles[0]) - a
        d = np.searchsorted(t, middles[-1]) - a
        x[a + c : a + d, 1] = (np.interp(t[a:b], middles, tops) - low)[c:d]
    return x


# How far up a violinist would play it, whose lessons the performer had (the lowest strings together), and whose sound it gets.
PARTS = {"violin": (0, "v1", "v2"), "viola": (7, "ai", "ai"), "cello": (19, "ci", "cp"), "bass": (27, "bi", "bv")}
# The highest key heard in each player's lessons (the first's highest written note is 95; at 96 there are 0.3 % of its high sounds, a vibrato's upper edge). What the network plays above it is a guess: brightness jumps by up to 13 dB from key to key.
HIGHEST = {"v1": 96, "v2": 89, "ci": 81, "cp": 64, "bi": 66, "bv": 52}
BEYOND = {"cp": "ci", "ci": "v1", "v2": "v1"}  # to whom a violist leans above that


def blend(part, k, top=0):
    """{learned player: share} of player k in a phrase whose highest note is `top`: who has no lessons there has the least share, or none."""
    _, one, other = PARTS[part]
    if part == "viola":
        other, share = VIOLAS[k % len(VIOLAS)]
        while top > HIGHEST[other] and other in BEYOND:
            other = BEYOND[other]
    else:
        share = PLACES[k % len(PLACES)]
        if top > min(HIGHEST[one], HIGHEST[other]):
            share = 0.2 if HIGHEST[one] > HIGHEST[other] else 0.8
    return {one: 1 - share, other: share}


# The middle course of 60 real short strokes of a violin, a hundredth of a second a step, from 0.06 s before their loudest: dB under
# it, and dB brighter than its held notes.
STROKE = np.array([
    [-15.6, -11.8, -7.9, -4.4, -2.7, -0.8, 0.0, -0.7, -2.1, -3.4, -4.5, -5.6, -7.0, -8.3, -9.5, -9.8, -10.7, -11.4,
     -12.4, -13.7, -14.8, -16.2, -17.7, -18.7, -19.8, -21.2, -22.0, -23.3, -24.0, -24.9, -25.7, -26.8, -27.5, -29.1, -30.6, -31.4],
    [11.0, 11.1, 7.7, 7.2, 4.9, 4.5, 4.1, 3.3, 2.8, 2.3, 2.0, 1.8, 0.6, 1.4, 1.0, 1.0, -1.1, -1.9,
     -3.8, -3.6, -3.9, -2.7, -2.4, -3.2, -3.1, -4.7, -5.2, -4.8, -4.2, -5.4, -4.9, -5.3, -6.2, -6.8, -7.8, -8.5],
])  # fmt: skip


def struck(x, notes, dice, brief=0.2, rest=0.03, over=0.08, plans=None):
    """Short notes with a rest behind them as a bow plays them: `STROKE`, its top held for what is written over `over` seconds.
    `plans`: single real strokes in `STROKE`'s place, one drawn for each note."""
    x, t = x.copy(), np.arange(len(x)) / 100
    for i, (on, end, key, *_) in enumerate(notes):
        until = notes[i + 1][0] if i + 1 < len(notes) else end + 0.4
        if end - on > brief or until - end < rest or (i and on - notes[i - 1][1] < rest):
            continue
        a, b = np.searchsorted(t, [on - 0.02, min(until - 0.02, on + 0.6)])
        since = t[a:b] - on + 0.02  # the stroke's first step lies 16 dB under its top
        held = 0.025 + max(end - on - over, 0)  # and a little: the network's own stir ends its strokes early
        at = np.where(since < 0.06, since, np.maximum(since - held, 0.06)) * 100
        steps, stroke = np.arange(STROKE.shape[1]), STROKE if plans is None else plans[dice.integers(len(plans))]
        x[a:b, 1] = np.interp(at, steps, stroke[0]) + dice.normal() * 1.0
        x[a:b, 1] = np.where(at > steps[-1], -45, x[a:b, 1])
        x[a:b, 2] = np.interp(at, steps, stroke[1]) + 3  # the network stays that much under what is asked here
        x[a:b, 0] = key + 0.08 * np.clip(dice.normal(), -2, 2)
        before = np.searchsorted(t, max(on - 0.1, notes[i - 1][1] + 0.3 if i else 0))
        x[before:a, 1] = np.minimum(x[before:a, 1], -45)
    return x


class Players:
    """One part's players: the performer that knows notes, and the instrument network, with the players it was taught by."""

    def __init__(self, checkpoint, material, performer, part="violin"):
        import torch

        torch.cuda.set_per_process_memory_fraction(float(os.environ.get("CARD", 0.24)))
        import teach  # noqa: F401
        import voice as instrument
        from judge import open_net
        from phrases import knows

        torch.set_num_threads(4)
        known = len(knows(np.array([[0, 50, 60.0]]), 50, "violin", "normal")[0][0])
        self.performer, self.told = performer, teach.width(performer, known)
        self.net = open_net(performer, known + self.told, "cpu")
        # Each instrument's own standing set, where one was chosen; the lower ones' held notes with calm filters.
        own = Path(str(checkpoint).replace("-rest.pt", f"-rest-{part}.pt"))
        self.voice, self.names, _ = instrument.load(own if own.exists() else checkpoint)
        if part != "violin":
            sys.path.append(str(HERE.parent / "clarinet"))
            import calm

            self.voice.net.filters = calm.calm(self.voice.net, "tone", -calm.MS)
        self.up, self.one, self.other = PARTS[part]
        self.part = part
        takes = [t for t in instrument.everything(material) if t["part"] == "train"]
        learned = [t for t in takes if t["singer"] in (self.one, self.other)]
        self.middles = {who: np.array(instrument.middle([t for t in takes if t["singer"] == who])) for who in {t["singer"] for t in takes}}
        # How much brighter a player is a decibel louder, within a take.
        slopes = []
        for t in learned:
            on = ((t["unlike"] < 0.5) & (t["level"] > t["level"].max() - 25)).numpy()
            slopes.append(np.polyfit(t["level"].numpy()[on], t["bright"].numpy()[on], 1)[0])
        self.slope = float(np.median(slopes))
        print("a decibel louder is", round(self.slope, 2), "dB brighter; the players' middles", {k: v.round(1).tolist() for k, v in self.middles.items()})

    def middle(self, k, top=0):
        """The loudness and brightness that player k's curves stand on in a phrase whose highest note is `top`."""
        return sum(share * self.middles[who] for who, share in blend(self.part, k, top).items())

    def play(self, score, k, seed=1, share=1.0, land=False, steady=False, top=None, song=None):
        """Player k's sound of these notes, from LEAD before the first; its curves, its notes, and how far the performer strayed.
        `top`: the gain that is as loud as the part gets, if not in these notes."""
        import teach
        import torch
        import together
        import voice as instrument
        from breath import stray
        from judge import frames, perform
        from phrases import FLOOR, STEP, Phrase, knows
        from phrases import LEAD as BEFORE

        voice, slope = self.voice, self.slope
        rules = os.environ.get("RULES", "" if self.told else "levelled bowed drawn struck held marked risen").split()
        plain = [(a + LEAD, b + LEAD, key) for a, b, key, *_ in score]
        count = int((plain[-1][1] + REST) * 100) // STEP * STEP
        dice = np.random.default_rng([seed, k])
        mine = placed(plain, dice) if land else together.moved([plain], plain, dice)[0]
        line = np.array(mine) * [100, 100, 1]
        line[:, 2] += self.up
        # It begins as long before its first note as in its lessons; where it never was, it stands there at full strength and the network clicks.
        early = max(int(line[0, 0]) - BEFORE, 0) // STEP * STEP
        line[:, :2] -= early
        count -= early
        known, now = knows(line, count, "violin", "normal")
        if self.told:
            # The marks against the passage's middle one, which the network never hears: it is only louder or softer. Where the lessons laid a line under a note, its
            # mark is its upper quarter, the line's too; performers without that were judged by the mark at a note's beginning. What is laid on is the same.
            wide = np.array([n[3] for n in score], float)
            marks = wide + [upper(n[4], n[1] - n[0]) if len(n) > 4 else 0.0 for n in score] if teach.laid(self.performer) else wide
            loud = np.clip(marks - float(np.median(marks)), -12, 12)
            known = np.concatenate([known, teach.asked(self.performer, line, count, loud, wide=self.told, swells=[len(n) > 4 and n[4] is not None for n in score], swing=teach.STEADY if steady else ALONE)], 1)
        most_high = max(n[2] for n in score)
        shared = blend(self.part, k, most_high)
        place = PLACES[k % len(PLACES)] if self.part == "viola" else shared[self.other]  # between the two violinists the performer knows
        whose = self.net.who(torch.tensor([0, 1])).detach()
        whose = ((1 - place) * whose[0] + place * whose[1])[None]
        p = Phrase("s", "test", "s", 0, line, known, now, None)
        # The truest of some draws: of single ones one in four strays by semitones after a long leap.
        x = min(perform(self.net, [p] * int(os.environ.get("DRAWS", GAME)), 1000 * seed + k, 1.0, "cpu", whose), key=lambda x: stray(line, x) + (teach.astray(line, x) if self.told else 0))
        strays = stray(line, x)
        if share < 1:
            x = together.narrowed(x, line / [STEP, STEP, 1], [share] * len(line))
        x = np.concatenate([np.tile([x[0, 0], FLOOR, x[0, 2]], (early // STEP, 1)), x])
        count += early
        x = frames(x) - [self.up, 0, 0]
        if steady and "levelled" in rules:
            x = levelled(x, mine, slope)
        if land:
            x = drawn(x, mine) if "drawn" in rules else x
            x = bowed(x, mine, dice) if "bowed" in rules else x
            x = struck(x, mine, dice) if land != "noshort" and "struck" in rules else x
        if steady and "held" in rules:
            x = held(x, mine, slope)
        # The score's loudness: straight from note to note, as the lanes and hairpins mean it.
        swell = np.interp(np.arange(len(x)) / 100, [n[0] for n in mine], [n[3] for n in score]) + LOUD
        if self.told:
            swell = teach.course(np.array([n[:3] for n in mine]) * [100, 100, 1], wide, len(x), 100, inside=[n[4] if len(n) > 4 else None for n in score]) + LOUD
        swell -= max(n[3] for n in score) if top is None else top
        x[:, 1] += np.where(x[:, 1] > -29, swell, 0)
        x[:, 2] += slope * swell
        if steady and "marked" in rules:
            most = max(n[3] for n in score) if top is None else top
            more = marked(x[:, 1], mine, [USUAL + LOUD + n[3] - most for n in score])
            x[:, 1] += np.where(x[:, 1] > -29, more, 0)
            x[:, 2] += slope * more
        # The performer may stand at full strength before its first note; let in there, the network clicks.
        rise = 1 if "risen" not in rules else np.clip((np.arange(len(x)) / 100 - mine[0][0] + 0.05) / 0.08, 0, 1)
        x[:, 1] -= np.where(x[:, 1] > -29, 24 * (1 - rise), 0)
        sounds = (np.arange(len(x)) / 100 > mine[0][0] - 0.05) & (np.arange(len(x)) / 100 < mine[-1][1] + 0.15)
        at = np.arange(int(count / 100 * RATE) // instrument.HOP) * instrument.HOP / RATE * 100
        key, level, bright = (torch.tensor(np.interp(at, np.arange(len(x)), c), dtype=torch.float32) for c in x.T)
        off = torch.tensor(np.interp(at, np.arange(len(x)), sounds.astype(float)) < 0.5) | (level < -29)
        middle = self.middle(k, most_high)
        shares = torch.zeros(1, len(at), instrument.hybrid.VOWELS, device="cuda")
        shares[..., 0] = 1
        who = torch.zeros(1, len(self.names), device="cuda")
        for name, share in shared.items():
            who[0, self.names.index(name)] = share
        level = torch.where(off, torch.tensor(-34.0), level + float(middle[0]))
        given = [v.float().cuda()[None] for v in (440 * 2 ** ((key - 69) / 12), level, bright + float(middle[1]), ~off)]
        voice.net.size = SIZES[k % len(SIZES)]
        if song and k == 0:
            export(voice, [*given, shares], who, song)
        y = instrument.play(voice, [*given, shares, who], 100 * seed + k)
        # Leaning over changes who plays, not how loud: the players' recordings differ in that.
        return y.cpu().numpy() * 10 ** ((float(self.middle(k)[0]) - float(middle[0])) / 20), x, mine, strays


def sing(asked, checkpoint, material, performer, folder, players=12, share=1.0, seed=1, song=None, land=False, part="violin", steady=False):
    score = json.load(open(asked))["notes"]
    band = Players(checkpoint, material, performer, part)
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "score.json").write_text(Path(asked).read_text())
    for k in range(players):
        y, x, mine, strays = band.play(score, k, seed, share, land, steady, song=song)
        print(k, "strays by", round(strays, 2), "semitones in all", flush=True)
        np.save(folder / f"{k}.npy", y)
        np.savez(folder / f"{k}.curves.npz", x=x, notes=np.array(mine))
    print(folder, players, "players")


def export(voice, given, who, out):
    """The weights and one player's song for `../live`, as its `export.py` writes them."""
    import struct

    import torch

    kept, ask, draw = {}, voice.controls, torch.randn
    voice.controls = lambda *a: kept.setdefault("controls", ask(*a))
    torch.randn = lambda *a, **k: kept.update(noise=draw(*a, **k)) or kept["noise"]
    hook = voice.net.trunk.register_forward_hook(lambda m, i, o: kept.update(trunk=o))
    torch.manual_seed(1)
    with torch.no_grad():
        y = voice(*given, who, torch.tensor([0.37], device="cuda"))[0]
    voice.controls, torch.randn = ask, draw
    hook.remove()
    t, out = voice.net.trunk, Path(out)
    out.mkdir(parents=True, exist_ok=True)

    def raw(file, *tensors):
        for v in tensors:
            file.write(np.ascontiguousarray(v.detach().cpu().numpy(), "<f4").tobytes())

    with open(out / "weights.bin", "wb") as f:
        f.write(struct.pack("<4I", t.into.in_features, t.into.out_features, len(t.near), t.out.out_features))
        raw(f, t.into.weight, t.into.bias)
        for near, norm, mix in zip(t.near, t.norm, t.mix):
            raw(f, near.weight[:, 0], near.bias, norm.weight, norm.bias, mix[0].weight, mix[0].bias, mix[2].weight, mix[2].bias)
        raw(f, t.out.weight, t.out.bias)
    with open(out / "violin.song", "wb") as f:
        f.write(struct.pack("<I3f", given[0].shape[1], voice.net.size, float(getattr(voice, "breath", 0.0)), 0.37))
        raw(f, (who @ t.who.weight)[0], *(g[0] for g in given[:4]), given[4][0], kept["controls"][0, :, instrument_controls():], kept["noise"][0])
    with open(out / "violin.torch", "wb") as f:
        raw(f, kept["trunk"][0], y)


def instrument_controls():
    import hybrid

    return hybrid.CONTROLS


def shadow(x, late, depth, speed):
    """`../live`'s: the finished sound late by `late` samples, wandering by `depth`, `speed` turns a second."""
    t = np.arange(len(x))
    at = t - late - depth * np.sin(2 * np.pi * (late * 0.618 % 1 + speed * t / RATE))
    return np.interp(at, t, x, left=0)


def doubled(x, many, depth=40, k=0):
    """`many` doubles beside a player; each player's wander at a pace of their own."""
    return x + sum(shadow(x, 900 + 500 * c + 60 * k, depth, 0.3 + 0.1 * c + 0.023 * k) for c in range(many))


def level_by(x, score):
    """The dB that bring a player's notes to the score's gains, by their middle, each by its length: a performer's own middle differs by 7."""
    if not score or "top" not in score:
        return 0
    notes = score["notes"]
    power = [10 * np.log10(np.mean(x[int((a + LEAD) * RATE) : int((b + LEAD) * RATE) + 1] ** 2) + 1e-9) for a, b, *_ in notes]
    miss, long = np.array([g - p for p, (_, _, _, g, *_) in zip(power, notes)]), np.array([b - a for a, b, *_ in notes])
    order = miss.argsort()
    voice = score["top"] - max(n[3] for n in notes)  # the channel's own
    return voice + float(miss[order][np.searchsorted(long[order].cumsum(), long.sum() / 2)])


def mix(asked, stems, out, name, players, doubles, *parts, wide=0.12, depth=100):
    """The passage with these violins in today's place, as loud as today's; and them alone."""
    import tempfile

    from demo import loudness
    from scipy.io import wavfile
    from scipy.signal import resample_poly

    asked = json.load(open(asked))
    begin = asked["begin"]
    n = int(min(asked["notes"][-1][1], 30) * 48000)
    cut = lambda file: wavfile.read(f"{stems}/{file}.wav")[1][int(begin * 48000) :][:n].astype(float)
    orchestra, today = cut("without"), cut("alone")

    def loud(x):
        with tempfile.TemporaryDirectory() as folder:
            wavfile.write(f"{folder}/x.wav", 48000, (x * 0.5 / np.abs(x).max()).astype(np.float32))
            return loudness(f"{folder}/x.wav") + 20 * np.log10(np.abs(x).max() / 0.5)

    ours = today
    if parts:
        ours, players, doubles = np.zeros((n, 2)), int(players), int(doubles)
        seat = lambda x, pan: x[:, None] * [np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)]
        for part in parts:
            folder, pan = part.rsplit(":", 1)
            score = Path(folder) / "score.json"  # each player as loud beside the others as the score has them
            asked_of = json.loads(score.read_text()) if score.exists() else None
            pool = sorted(Path(folder).glob("[0-9]*.npy"), key=lambda f: int(f.stem))
            who = np.random.default_rng(0).permutation(len(pool))[:players] if players > 1 else [0]
            for j, k in enumerate(who):
                x = np.load(pool[k]).astype(float)
                x *= 10 ** (level_by(x, asked_of) / 20)
                at = float(pan) + (wide * (2 * j / (players - 1) - 1) if players > 1 else 0)
                stereo = seat(x, at)
                for c in range(doubles):
                    # A double sits elsewhere in its section than the player it is made of.
                    stereo += seat(shadow(x, 900 + 500 * c + 60 * j, depth, 0.3 + 0.1 * c + 0.023 * j), float(pan) + wide * (((j + 3 * (c + 1)) % 7) / 3 - 1))
                stereo = resample_poly(stereo, 160, 147, axis=0)[int(LEAD * 48000) :][:n]
                ours[: len(stereo)] += stereo
        ours *= 10 ** ((loud(today) - loud(ours)) / 20)
    ramp = np.minimum(np.minimum(np.arange(n) / 2400, 1), (n - np.arange(n)) / 28800).clip(0, 1)[:, None]
    # One factor for every version, so that the orchestra is the same in all.
    same = 10 ** ((float(os.environ.get("LOUD", -20)) - loud(orchestra + today)) / 20)
    for tail, x in (("", orchestra + ours), ("_alone", ours)):
        x = x * ramp * same
        db = 10 * np.log10((x[: n // 4800 * 4800].reshape(-1, 9600) ** 2).mean(1) + 1e-12)
        # Alone they rest between their phrases: the middle is that of the sound.
        over, peak = db.max() - np.median(db[db > db.max() - 40] if tail else db), 20 * np.log10(np.abs(x).max())
        assert over <= 16 and peak < -0.2, (name, over, peak)
        wavfile.write(f"{out}/{name}{tail}.wav", 48000, np.round(x * 32767).astype(np.int16))
        print(f"{name}{tail}: {loud(x):.1f} LUFS, peak {peak:.1f} dB, loudest tenth {over:.1f} dB over the middle")


def judged(x, score, lead=LEAD, length=1.5):
    import many

    out = []
    for a, b, key, *_ in score:
        t = a + lead + 0.3
        while t + length <= b + lead - 0.1:
            out.append(many.of(x[int(t * RATE) : int((t + length) * RATE)], key))
            t += length
    return np.array(out)


def main():
    what, *rest = sys.argv[1:]
    if what == "notes":
        return notes(*rest)
    if what == "sing":
        import argparse

        ask = argparse.ArgumentParser()
        for name in ("asked", "checkpoint", "material", "performer", "folder"):
            ask.add_argument(name)
        ask.add_argument("--players", type=int, default=12)
        ask.add_argument("--share", type=float, default=1.0)
        ask.add_argument("--seed", type=int, default=1)
        ask.add_argument("--land", nargs="?", const=True, default=False, help="every note's middle to its written pitch, and every stroke of a tremolo")
        ask.add_argument("--steady", action="store_true", help="long notes held as a section holds them")
        ask.add_argument("--part", choices=PARTS, default="violin")
        ask.add_argument("--song", help="a folder for `../live`'s files of the first player")
        return sing(**vars(ask.parse_args(rest)))
    if what == "mix":
        return mix(*rest)
    score = json.load(open(rest[0]))["notes"]
    print("players, doubles each, wander: agreement (middle, nine tenths), rise and fall, width; the four choices' middles")
    for folder in rest[1:]:
        pool = [np.load(f) for f in sorted(Path(folder).glob("[0-9]*.npy"))]
        for n in (1, 2, 3, 4, 5, 6):
            for doubles, depth in ((0, 0), (1, 40), (2, 40), (1, 100), (2, 100)):
                rows = []
                for choice in range(4):
                    who = np.random.default_rng(choice).permutation(len(pool))[:n]
                    rows.append(judged(sum(doubled(pool[k], doubles, depth, j) for j, k in enumerate(who)), score))
                each = [np.median(r[:, 0 + 1]) for r in rows]
                r = np.concatenate(rows)
                good = 0.09 <= np.median(r[:, 1]) <= 0.44 and np.quantile(r[:, 1], 0.9) < 0.5
                print(f"{Path(folder).name:12}{n} {doubles} {depth:4}: {np.median(r[:, 1]):.2f} {np.quantile(r[:, 1], 0.9):.2f}  {np.median(r[:, 0]):.1f}  {np.median(r[:, 2]):.1f}   " + " ".join(f"{v:.2f}" for v in each) + ("  like many" if good else ""), flush=True)


if __name__ == "__main__":
    main()
