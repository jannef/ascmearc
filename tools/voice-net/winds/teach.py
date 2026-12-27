"""The performers of the last round, FAMILY=winds or brass: told what `../INPUTS.md` says (block 1), with its columns and in its order.

    teach.py train.py SHARED OUT --seed 1 --from BEST.pt        SHAPES=6: the music in six more shapes; HOW=1: rows 9 to 12 are told too, else 0

A note's loudness is dB over what its player usually has *at that key* (a horn's low notes are 20 dB under its high ones at one mark). It is told, and taken from the curves with the treble that goes with it;
`whole` lays both on again, and the usual loudness at the key with them. That and `BRIGHTER` are the player's data and stand beside the weights (`usual.json`).
One collection of single notes (I) was levelled file by file by who made it: there the mark in the file's name is told, `MARK` dB.
"""

import csv
import json
import os
import re
import runpy
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "curves"))
import phrases  # noqa: E402
from marks import LOUD, course, measured, played, told, written  # noqa: E402

FAMILIES = {
    "winds": (["c1", "cP5", "cP6", "cP10", "i1", "l1", "lV", "lI", "lA", "lJ", "kR", "kV", "o1", "aV", "aI", "aM", "e1", "sV", "sI"], ["clarinet", "flute", "piccolo", "oboe", "english_horn", "bassoon"]),
    "brass": (["hI", "hV", "h11", "p1", "f1", "b2", "b3", "t3", "u3", "h9", "oI", "pI", "pJ", "pR", "pV", "tI", "tO", "tV", "uI", "uV"], ["baritone", "horn", "flugelhorn", "trumpet", "trombone", "tuba"]),
}
PLAYERS, KINDS = FAMILIES[os.environ.get("FAMILY", "winds")]
BRIGHTER = {"horn": 1.05, "trombone": 1.0, "trumpet": 0.25, "tuba": 0.4, "clarinet": 0.3, "bassoon": 0.3, "piccolo": 0.2}  # dB brighter a dB louder, the others 0
MARK = {"pp": -7.0, "mf": 0.0, "n": 10.5, "ff": 10.5}
WIDE = 12  # rows 1 to 12
MOST = 12.0  # dB, the list's range
EVEN = 150  # frames to either side: how far a mark over notes reaches, for a score made of a recording
assert len(phrases.VOWELS) == len(KINDS) and len(PLAYERS) <= len(phrases.SINGERS)


def named():
    phrases.SINGERS[: len(PLAYERS)] = PLAYERS
    phrases.VOWELS[:] = KINDS
    phrases.MANNERS[:2] = ["normal", "exaggerated"]


named()


def single(take):
    """Whether a take is single notes one after another and no music."""
    return bool(re.match(r"[a-z][A-Z](?!\d)|i1_", take)) and not take.startswith("cP")


def apart(take):
    """What of a player was levelled apart from the rest: a mark's files, a take of music, or nothing."""
    kind = re.match(r"[a-z]I(pp|mf|n|ff)", take)
    return kind[1] if kind else "" if single(take) else take


class Usual:
    """A player's mezzo-forte: by key, how loud an upper quarter lies (dB over the middle of the player's notes), a curve through all notes with the marks or takes apart."""

    def __init__(self, rows, shared):
        got = [(self.of(r, shared), apart(r["id"])) for r in rows]
        names = sorted({name for _, name in got})
        key, level, bright = np.concatenate([np.stack(g) for g, _ in got], 1)
        of = np.concatenate([[names.index(name)] * len(g[0]) for g, name in got])
        ok = np.isfinite(level) & np.isfinite(bright)
        high = (key - 60) / 12
        shape = np.stack([high, high**2], 1) if single(rows[0]["id"]) else high[:, None]  # chorale parts are narrow
        fit = np.linalg.lstsq(np.concatenate([shape, np.eye(len(names))[of]], 1)[ok], level[ok], rcond=None)[0]
        self.fit, self.level = fit[: shape.shape[1]], dict(zip(names, fit[shape.shape[1] :]))
        mf = ok & (of == names.index("mf")) if "mf" in names else ok
        self.middle, self.bright = float(np.median(self.slant(key[ok]))), float(np.median(bright[mf]))
        self.low, self.high = float(key[ok].min()), float(key[ok].max())

    def slant(self, key):
        high = (np.asarray(key, float) - 60) / 12
        return sum(f * high ** (n + 1) for n, f in enumerate(self.fit))

    def at(self, key):
        """dB over the player's middle; past the player's own keys as at the last one."""
        return self.slant(np.clip(key, self.low, self.high)) - self.middle

    @staticmethod
    def of(row, shared):
        """Each note's key, upper quarter, and middle brightness."""
        notes = np.array(json.loads((shared / "scores" / f"{row['id']}.json").read_text())["notes"])[:, :3] * [100, 100, 1]
        data = np.load(shared / "curves" / f"{row['id']}.npz")
        level = data["level"][: len(data["level"]) // 2 * 2].reshape(-1, 2).mean(1).astype(float)
        bright = [np.nanmedian(data["bright"][int(a + 0.1 * (b - a)) : int(a + 0.6 * (b - a)) + 1]) for a, b, _ in notes]
        return notes[:, 2], measured(notes, level)[0], np.array(bright)


KNOWN = {}


def usual(singer, shared):
    shared = Path(shared)
    if (singer, shared) not in KNOWN:
        rows = [r for r in csv.DictReader(open(shared / "split.csv")) if r["singer"] == singer]
        KNOWN[singer, shared] = Usual([r for r in rows if r["part"] == "train"] or rows, shared)
    return KNOWN[singer, shared]


plain = phrases.of_take


def of_take(row, shared):
    """`phrases.of_take`, each breath with `loud`, its notes' dB over the usual at their keys, and `base`, what else playing adds: the usual itself."""
    shared = Path(shared)
    mine, name = usual(row["singer"], shared), apart(row["id"])
    notes, upper, bright = Usual.of(row, shared)
    found = list(plain(row, shared))
    data = np.load(shared / "curves" / f"{row['id']}.npz")
    sung = np.zeros(len(data["key"]), bool)
    score = json.loads((shared / "scores" / f"{row['id']}.json").read_text())
    cut, starts = score.get("cut"), 100 * np.array([n[0] for n in score["notes"]])
    for on, off, _ in np.array(score["notes"])[:, :3] * [100, 100, 1]:
        sung[int(on) : int(off)] = True
    middle = np.median(data["level"][sung])  # what `phrases.tidy` took away
    here = mine.level.get(name)
    if here is None:  # a take the player's mezzo-forte was not learned from
        here = float(np.median(upper - mine.slant(np.clip(notes, mine.low, mine.high))))
    for p in found:
        # In the take's own dB an usual note of key k has its upper quarter at slant(k) + here - middle.
        there = mine.slant(np.clip(p.notes[:, 2], mine.low, mine.high)) + here - middle
        p.loud = measured(p.notes, p.curves[:, 1])[0] - there + (MARK.get(name, 0.0) if single(row["id"]) else 0.0)
        p.loud, p.rest = np.clip(p.loud, -MOST, MOST), p.loud - np.clip(p.loud, -MOST, MOST)  # the rest of an outlier stays in the curve
        p.base = mine.at(p.notes[:, 2])
        p.cut = None  # the recording's own label, where there is one: which notes are cut short
        if cut is not None:
            began = np.round(p.notes[:, 0] + 100 * p.begin)
            p.cut = np.array([cut[int(np.abs(starts - b).argmin())] for b in began], float)
        if single(row["id"]):  # beside the player's others: brighter or darker than its mezzo-forte
            loud = sung & (np.maximum(data["level"] - middle, phrases.FLOOR) > -22)
            p.curves[:, 2] += np.median(data["bright"][loud]) - mine.bright
        yield p


phrases.of_take = of_take


def kind_of(p):
    return KINDS[int(p.score[0, kinds_at() :][: len(KINDS)].argmax())]


def kinds_at():
    """Where in a row the kinds stand, with the marks after them or not."""
    known = phrases.knows(np.array([[0.0, 10.0, 60.0]]), 10, KINDS[0], "normal")[0].shape[1]
    return known - len(phrases.MANNERS) - len(KINDS)


def level_flat(x, notes):
    """The curves with each note's upper quarter at `LOUD` dB, and what was taken from each (`marks.flat` without its treble, which goes with the loudness told and not with the key's)."""
    x, all_ = x.copy(), np.zeros(len(notes))
    for _ in range(4):
        more = measured(notes, x[:, 1])[0] - LOUD
        x[:, 1] -= np.where(x[:, 1] > -25, course(notes, more, len(x), 50), 0)
        all_ += more
    return x, all_


def whole(p, x, loud=None):
    """Drawn curves (or a lesson's) as they sound: the told loudness, the key's usual one, and the treble that goes with the told one, laid on. For a player's middle at 0 dB."""
    loud = p.loud if loud is None else loud
    out = x.copy()
    more = course(p.notes, loud + p.base, len(x), 50)
    out[:, 1] = np.where(x[:, 1] > phrases.FLOOR + 1, np.maximum(x[:, 1] + more, phrases.FLOOR), x[:, 1])
    out[:, 2] += BRIGHTER.get(kind_of(p), 0.0) * course(p.notes, loud, len(x), 50)
    return out


def asked(p, loud, rise=None, swing=None, known=True, how=None):
    """The score's row with block 1 after it."""
    nothing = np.zeros(len(p.notes))
    rows = told(p.notes, len(p.now) * phrases.STEP, loud, nothing if rise is None else rise, nothing if swing is None else swing, known=known, how=how, wide=WIDE)
    if not os.environ.get("HOW"):
        rows[:, 8:] = 0
    return np.concatenate([p.score, rows], 1)


def evened(notes, own):
    """Each note's loudness with its neighbours', by how long each sounds within `EVEN`: what a score says of it, and no more."""
    share = np.array([[max(0.0, min(b, d + EVEN) - max(a, c - EVEN)) for a, b, _ in notes] for c, d, _ in notes])
    return share @ own / share.sum(1)


def between():
    """`../instruments/teach.py`'s curves between their steps, which keep a vibrato's peaks."""
    import importlib.util

    spec = importlib.util.spec_from_file_location("strings_between", HERE.parent / "instruments" / "teach.py")
    strings = importlib.util.module_from_spec(spec)
    kept = [list(n) for n in (phrases.SINGERS, phrases.VOWELS, phrases.MANNERS)]
    spec.loader.exec_module(strings)  # puts its own names in the lists
    phrases.SINGERS[:], phrases.VOWELS[:], phrases.MANNERS[:] = kept
    return strings.between


def more(many):
    """`phrases.load`, whose music comes in `many` more shapes: up to an octave lower or half one higher, its steps up to twice as wide, from a tenth slower to more than twice as quick."""
    before, places = phrases.load, between()

    def load(shared, parts, only=""):
        out = before(shared, parts, only)
        if set(parts) != {"train"}:
            return out
        dice = np.random.default_rng(7)
        for p in list(out):
            if single(p.id):
                continue
            for _ in range(many):
                wide, pace, up = dice.choice([1.0, 1.0, dice.uniform(1.2, 2.0)]), float(np.exp(dice.uniform(np.log(0.4), np.log(1.1)))), int(dice.integers(-12, 7))
                centre = float(np.median(p.notes[:, 2]))
                to = lambda k, wide=wide, centre=centre, up=up: np.round(centre + wide * (k - centre)) + up  # a key's new one
                near = np.arange(np.floor(p.curves[:, 0].min()) - 1, np.ceil(p.curves[:, 0].max()) + 2)
                at, on = (np.stack([k - 0.4, k + 0.4], 1).ravel() for k in (near, to(near)))
                notes = np.stack([p.notes[:, 0] * pace, p.notes[:, 1] * pace, to(p.notes[:, 2])], 1)
                count = int(len(p.now) * pace)
                if count < 15:
                    continue
                score, now = phrases.knows(notes, count * phrases.STEP, kind_of(p), "normal")
                x = places(np.arange(count) / pace, p.curves)
                x[:, 0] = np.interp(x[:, 0], at, on)
                new = phrases.Phrase(p.id, p.part, p.group, p.singer, notes, score, now, x.astype(np.float32), p.begin)
                new.loud, new.base, new.rest, new.cut = p.loud, p.base, p.rest, p.cut
                out.append(new)
        return out

    phrases.load = load


def marks(many=3):
    """`phrases.load` with block 1: each lesson as it was, once with nothing told (one in five), and `many` times with the long notes steadier or livelier."""
    before = phrases.load

    def swung(x, notes, share, slope):
        """The slow course of the long notes `share` times as wide."""
        x, more = x.copy(), np.zeros(len(x))
        for on, off, _ in notes:
            a, b = int(on / phrases.STEP) + 5, min(int(off / phrases.STEP) - 5, len(x))
            if b - a >= 40:
                slow = np.convolve(np.pad(x[a:b, 1], 10, mode="edge"), np.hanning(23)[1:-1] / np.hanning(23).sum(), "valid")
                more[a:b] = (share - 1) * (slow - slow.mean()) * np.minimum(1, np.minimum(np.arange(b - a), np.arange(b - a)[::-1]) / 8)
        x[:, 1] += more
        x[:, 2] += slope * more
        return x

    def load(shared, parts, only=""):
        out, dice, learn = [], np.random.default_rng(11), set(parts) == {"train"}
        for p in before(shared, parts, only):
            slope = BRIGHTER.get(kind_of(p), 0.0)
            for k in range(2 + many if learn else 1):
                x = swung(p.curves, p.notes, dice.uniform(0.1, 1.1), slope) if k > 1 else p.curves
                x, _ = level_flat(x, p.notes)
                x[:, 1] += np.where(x[:, 1] > -25, course(p.notes, p.rest, len(x), 50), 0)
                x[:, 2] -= slope * course(p.notes, p.loud, len(x), 50)
                if learn:  # the breath begins with its own first note: what sounds before it in the recording is the one before
                    t = (np.arange(len(x)) + 0.5) * phrases.STEP / 100
                    x[:, 1] = np.minimum(x[:, 1], LOUD + 3 - 24 * (1 - np.clip((t - p.notes[0, 0] / 100 + 0.05) / 0.08, 0, 1)))
                how = played(p.notes, x)
                if p.cut is not None:
                    how[:, 1] = p.cut
                score = asked(p, p.loud, *measured(p.notes, x[:, 1])[1:], known=k != 1, how=how)
                new = phrases.Phrase(p.id, p.part, p.group, p.singer, p.notes, score, p.now, x.astype(np.float32), p.begin)
                new.loud, new.base = p.loud, p.base
                out.append(new)
        return out

    phrases.load = load


def as_scored(p):
    """A recorded breath's row as a score would give it: marks over stretches of notes, nothing of the single note, its length for how it is played."""
    return asked(p, evened(p.notes, p.loud), how=written(p.notes)), evened(p.notes, p.loud)


if os.environ.get("SHAPES"):
    more(int(os.environ["SHAPES"]))
marks()

if __name__ == "__main__":
    sys.modules["family"] = sys.modules["__main__"]
    import importlib.util

    spec = importlib.util.spec_from_file_location("strings_teach", HERE.parent / "instruments" / "teach.py")
    strings = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(strings)  # puts its own names in the lists
    if os.environ.get("CPU"):
        strings.on_processor()
        import torch

        torch.cuda.get_rng_state = torch.get_rng_state  # there is no card to ask
        torch.cuda.set_rng_state = lambda state: None
    named()
    strings.widened()
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(HERE.parent / "curves" / sys.argv[0])
    runpy.run_path(sys.argv[0], run_name="__main__")
