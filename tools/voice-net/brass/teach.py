"""`../instruments/teach.py` for the players of brass: other names in the performer's lists, begun from the clarinet's performer, and told how loud.

    teach.py train.py SHARED OUT --seed 1 --from BEST.pt        on the processor with CPU=3; LOUD=1: told how loud; SHAPES=6: the music in six more shapes

**Told how loud** (`TOLD`): the score's own dynamic, in tens of dB over this player's mezzo-forte **at that key**, now and at the next note
(at one mark a horn's low notes are 20 dB under its high ones: told plain dB it would hear every low note as soft). A lesson's is measured: its notes' loudness, evened over a second and a half to either
side as a mark over notes is, so that how one note stands beside the next stays the performer's to choose. The curves of loudness and brightness are then the real dynamic's: over the player's mezzo-forte, not the take's middle.
Single notes give the range, for music for a small group is played at one loudness. One collection of them (I) was levelled file by file by who made it: there the mark in the file's name is told, `MARK` dB.

**Notes that were never played are no lesson** (`UNPLAYED`): some notes of a score do not sound in its recording (27.12: 20 of some 6,600 have no step within 14 dB of their asked loudness, most none at all). Taught with the rest they teach a
performer to fall silent now and then, which the pick among the draws then has to look for (`group.unheard`). The breath they stand in is left out. ASIDE=1 leaves out as well the breaths with a real quick note after a wide leap, to judge by.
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
sys.path[:0] = [str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
import phrases  # noqa: E402

FAMILIES = {
    "winds": (["c1", "cP5", "cP6", "cP10", "i1", "l1", "lV", "lI", "lA", "lJ", "kR", "kV", "o1", "aV", "aI", "aM", "e1", "sV", "sI"], ["clarinet", "flute", "piccolo", "oboe", "english_horn", "bassoon"]),
    "brass": (["hI", "hV", "h11", "p1", "f1", "b2", "b3", "t3", "u3", "h9", "oI", "pI", "pJ", "pR", "pV", "tI", "tO", "tV", "uI", "uV"], ["baritone", "horn", "flugelhorn", "trumpet", "trombone", "tuba"]),
}
PLAYERS, KINDS = FAMILIES[os.environ.get("FAMILY", "brass")]
MARK = {"pp": -7.0, "mf": 0.0, "n": 10.5, "ff": 10.5}  # dB of real dynamic (n: ff): one horn is -33, -26 and -15 bright at the three, the other 1.0 brighter for each dB (86 notes)
TOLD = slice(-8, -6)  # two of the manners' places, which no player of brass has
EVEN = 150  # frames to either side
UNPLAYED = -14.0  # dB under its asked loudness: a note never above it was not played
BRIGHTER = {"horn": 1.05, "trumpet": 0.25, "trombone": 1.0, "tuba": 0.4, "clarinet": 0.3, "bassoon": 0.3, "piccolo": 0.2}  # data of the instrument: dB brighter for each dB louder, single notes (horn: 1.03 and 1.08 of two players; trumpet 0.2 to 0.3; trombone 0.9 to 1.5; tuba 0.1 to 0.6)
assert len(phrases.VOWELS) == len(KINDS)


def single(take):
    """Whether a take is single notes one after another and no music."""
    return bool(re.match(r"[a-z][A-Z](?!\d)|i1_", take)) and not take.startswith("cP")


def named():
    phrases.SINGERS[: len(PLAYERS)] = PLAYERS
    phrases.VOWELS[:] = KINDS
    phrases.MANNERS[:2] = ["normal", "exaggerated"]


named()

def of_notes(notes, loud, steps):
    """What is told at each of a phrase's steps, `notes` (on, off, key; frames) having the dynamics `loud`: this note's and the next one's."""
    t = np.arange(steps) * phrases.STEP + (phrases.STEP - 1) / 2
    now = np.clip(np.searchsorted(notes[:, 0], t, side="right") - 1, 0, len(notes) - 1)
    return np.stack([loud[now], loud[np.minimum(now + 1, len(notes) - 1)]], 1).astype(np.float32) / 10


def usual_there(score):
    """What the told dynamic makes usual at each step: dB of loudness and of brightness over mezzo-forte, eased over a tenth of a second. The performer's curves are its own departures from it:
    a network that goes by small steps from where it stands never got from mezzo-forte's brightness to another's, and no lesson changes its loudness on the way as a score does."""
    loud = np.convolve(np.pad(10 * score[:, TOLD.start], 2, mode="edge"), np.ones(5) / 5, "valid")
    kind = KINDS[int(score[0, -len(phrases.MANNERS) - len(KINDS) : -len(phrases.MANNERS)].argmax())]
    return loud, BRIGHTER.get(kind, 0.0) * loud


def whole(score, x):
    """The performer's departures as the curves they stand for."""
    loud, bright = usual_there(score)
    out = x.copy()
    out[:, 1] = np.where(x[:, 1] > phrases.FLOOR + 1, np.maximum(x[:, 1] + loud, phrases.FLOOR), x[:, 1])
    out[:, 2] += bright
    return out


def evened(notes, own):
    """Each note's loudness with its neighbours', by how long each sounds within `EVEN`."""
    share = np.array([[max(0.0, min(b, d + EVEN) - max(a, c - EVEN)) for a, b, _ in notes] for c, d, _ in notes])
    return share @ own / share.sum(1)


def apart(take):
    """What of a player was levelled apart from the rest: a mark's files, a take of music, or nothing."""
    kind = re.match(r"[a-z]I(pp|mf|n|ff)", take)
    return kind[1] if kind else "" if single(take) else take


def unplayed(p):
    """Whether a note of the breath never comes near its asked loudness, past its first fifth, where the note before it may still sound."""
    t = np.arange(len(p.curves)) * phrases.STEP + (phrases.STEP - 1) / 2
    of = [np.searchsorted(t, [on + 0.2 * (off - on), off]) for on, off, _ in p.notes]
    return any(p.curves[a : max(b, a + 1), 1].max() < UNPLAYED for a, b in of if a < len(t))


def leaps(notes):
    """The notes joined to the one before, a fourth and more away, and under 0.4 s long."""
    return [i for i in range(1, len(notes)) if notes[i, 0] - notes[i - 1, 1] < 6 and abs(notes[i, 2] - notes[i - 1, 2]) >= 5 and notes[i, 1] - notes[i, 0] < 40]


def told():
    """`phrases.of_take`, whose curves stand over the player's mezzo-forte and whose score says how loud."""
    plain, known = phrases.of_take, {}

    def middles(row, shared):
        """Each note's loudness and brightness, the first half of what is held."""
        notes = np.array(json.loads((shared / "scores" / f"{row['id']}.json").read_text())["notes"]) * [100, 100, 1]
        data = np.load(shared / "curves" / f"{row['id']}.npz")
        held = [slice(int(a + 0.1 * (b - a)), int(a + 0.6 * (b - a)) + 1) for a, b, _ in notes]
        return np.array([[np.nanmedian(data[k][h]) for k in ("level", "bright")] for h in held]), notes, data

    def usual(row, shared):
        """The player's mezzo-forte: at each key how loud (a curve through all its notes, the marks or the takes apart), the middle of it, and how bright."""
        if row["singer"] not in known:
            rows = [r for r in csv.DictReader(open(shared / "split.csv")) if r["singer"] == row["singer"]]
            learned = [r for r in rows if r["part"] == "train"] or rows
            got = [(middles(r, shared), apart(r["id"])) for r in learned]
            names = sorted({name for _, name in got})
            key = np.concatenate([g[1][:, 2] for g, _ in got])
            level, bright = np.concatenate([g[0] for g, _ in got]).T
            of = np.concatenate([[names.index(name)] * len(g[1]) for g, name in got])
            ok = np.isfinite(level) & np.isfinite(bright)
            high = (key - 60) / 12
            shape = np.stack([high, high**2], 1) if single(row["id"]) else high[:, None]  # chorale parts are narrow
            fit = np.linalg.lstsq(np.concatenate([shape, np.eye(len(names))[of]], 1)[ok], level[ok], rcond=None)[0]
            by_key = lambda k, fit=fit[: shape.shape[1]]: sum(f * ((k - 60) / 12) ** (n + 1) for n, f in enumerate(fit))
            mf = ok & (of == names.index("mf")) if "mf" in names else ok
            known[row["singer"]] = by_key, dict(zip(names, fit[shape.shape[1] :])), float(np.median(by_key(key[ok]))), float(np.median(bright[mf]))
        return known[row["singer"]]

    def of_take(row, shared):
        alone = single(row["id"])
        by_key, own_level, middle, bright = usual(row, shared)
        name = apart(row["id"])
        if alone:
            _, notes, data = middles(row, shared)
            sung = np.zeros(len(data["key"]), bool)
            for on, off, _ in notes:
                sung[int(on) : int(off)] = True
            level = np.median(data["level"][sung])
            loud = sung & (np.maximum(data["level"] - level, phrases.FLOOR) > -22)
            over = np.array([level - own_level[name] - middle + MARK.get(name, 0.0), np.median(data["bright"][loud]) - bright])
        for p in plain(row, shared):
            if alone:
                heard = p.curves[:, 1] > phrases.FLOOR + 0.5
                p.curves[heard, 1] = np.maximum(p.curves[heard, 1] + over[0], phrases.FLOOR)
                p.curves[:, 2] += over[1]
            t = np.arange(len(p.curves)) * phrases.STEP
            own = [p.curves[(t >= a + 0.1 * (b - a)) & (t <= max(a + 0.6 * (b - a), a + 0.1 * (b - a) + 2)), 1] for a, b, _ in p.notes]
            own = np.array([np.median(o) if len(o) else 0.0 for o in own]) - by_key(p.notes[:, 2]) + middle
            p.score[:, TOLD] = of_notes(p.notes, evened(p.notes, own), len(p.score))
            loud, brighter = usual_there(p.score)
            heard = p.curves[:, 1] > phrases.FLOOR + 0.5
            p.curves[:, 1] = np.where(heard, np.maximum(p.curves[:, 1] - loud, phrases.FLOOR + 1), phrases.FLOOR)
            p.curves[:, 2] -= brighter
            if row["part"] == "train" and (unplayed(p) or os.environ.get("ASIDE") and leaps(p.notes)):
                continue
            yield p

    phrases.of_take = of_take


def more(many):
    """`phrases.load`, whose music comes in `many` more shapes: up to an octave lower or half one higher, its steps up to twice as wide, and from a tenth slower to more than twice as quick. A chorale has no
    arpeggio over two octaves in thirds of a second, which is what a horn is asked for. What the player does about each note stays: only the way between two keys is stretched."""
    plain = phrases.load

    def load(shared, parts, only=""):
        out = plain(shared, parts, only)
        if set(parts) != {"train"}:
            return out
        dice = np.random.default_rng(7)
        for p in list(out):
            if single(p.id):
                continue
            kind = KINDS[int(p.score[0, -len(phrases.MANNERS) - len(KINDS) : -len(phrases.MANNERS)].argmax())]
            for _ in range(many):
                wide, pace, up = dice.choice([1.0, 1.0, dice.uniform(1.2, 2.0)]), float(np.exp(dice.uniform(np.log(0.4), np.log(1.1)))), int(dice.integers(-12, 7))
                centre = float(np.median(p.notes[:, 2]))
                to = lambda k: np.round(centre + wide * (k - centre)) + up  # a key's new one
                near = np.arange(np.floor(p.curves[:, 0].min()) - 1, np.ceil(p.curves[:, 0].max()) + 2)
                at = np.stack([near - 0.4, near + 0.4], 1).ravel()
                on = np.stack([to(near) - 0.4, to(near) + 0.4], 1).ravel()
                notes = np.stack([p.notes[:, 0] * pace, p.notes[:, 1] * pace, to(p.notes[:, 2])], 1)
                count = int(len(p.now) * pace)
                if count < 15:
                    continue
                score, now = phrases.knows(notes, count * phrases.STEP, kind, "normal")
                t = np.arange(count) / pace
                x = np.stack([np.interp(t, np.arange(len(p.curves)), c) for c in p.curves.T], 1)
                x[:, 0] = np.interp(x[:, 0], at, on)
                score[:, TOLD] = np.stack([np.interp(t, np.arange(len(p.score)), c) for c in p.score[:, TOLD].T], 1)
                out.append(phrases.Phrase(p.id, p.part, p.group, p.singer, notes, score, now, x.astype(np.float32), p.begin))
        return out

    phrases.load = load


def strings():
    """`../instruments/teach.py`, whose names do not stay in the lists."""
    import importlib.util

    spec = importlib.util.spec_from_file_location("strings_teach", HERE.parent / "instruments" / "teach.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    named()
    return module


def mixed(path, share):
    """`phrases.load` with the made lines of `quick.py` among the lessons, `share` of the time; one in ten is for the exam."""
    plain = phrases.load

    def load(shared, parts, only=""):
        out, made, learn = plain(shared, parts, only), [], set(parts) == {"train"}
        if not set(parts) <= {"train", "val"}:
            return out
        for k, m in enumerate(np.load(path).values()):
            if (k % 10 == 9) == learn:
                continue
            count, player, kind = (int(v) for v in m[0])
            notes, loud, x = m[1 : count + 1].astype(float), m[count + 1 : 2 * count + 1, 0], m[2 * count + 1 :]
            score, now = phrases.knows(notes, len(x) * phrases.STEP, KINDS[kind], "normal")
            score[:, TOLD] = of_notes(notes, loud, len(score))
            made.append(phrases.Phrase(f"made#{k}", "train" if learn else "val", "made", player, notes, score, now, x))
        long = lambda some: sum(len(p.now) for p in some)
        return out + made * (max(1, round(share / (1 - share) * long(out) / long(made))) if learn else 1)

    phrases.load = load


def straight():
    """The performer whose last layer is handed the distance still to go as well, the first number it hears of itself. Through the layers alone, which flatten large numbers, it cannot say it back: from 8 to 12 semitones away it
    landed 2.6 off and made up the rest in steps. A performer without that column has it as noughts, and plays the same bits."""
    import net
    import torch

    begin, load = net.Performer.__init__, net.Performer.load_state_dict

    def init(self, score, hidden=128, layers=2, mix=8, **more):
        begin(self, score, hidden, layers, mix, **more)
        self.leave = torch.nn.Linear(hidden + score + 1, mix * 10)

    def forward(self, score, who, heard, state=None):
        x, state = self.rnn(torch.tanh(self.enter(torch.cat([score, who, heard], -1))), state)
        return self.leave(torch.cat([self.drop(x), score, heard[..., :1]], -1)), state

    def wider(self, weights, *more, **other):
        short = self.leave.weight.shape[1] - weights["leave.weight"].shape[1]
        if short:
            weights = {**weights, "leave.weight": torch.nn.functional.pad(weights["leave.weight"], (0, short))}
        return load(self, weights, *more, **other)

    net.Performer.__init__, net.Performer.forward, net.Performer.load_state_dict = init, forward, wider


if REACH := float(os.environ.get("REACH", 0)):  # semitones: how far a leap is told and its own distance heard, 12 and 8 without it
    strings()  # loading it does so
if STRAIGHT := bool(os.environ.get("STRAIGHT")):  # the last layer is handed the distance still to go
    straight()
if os.environ.get("LOUD"):
    told()
if os.environ.get("MADE"):
    mixed(os.environ["MADE"], float(os.environ.get("SHARE", 0.5)))
if os.environ.get("SHAPES"):
    more(int(os.environ["SHAPES"]))

if __name__ == "__main__":
    if os.environ.get("CPU"):
        import teach as reeds  # this file is __main__ here

        reeds.on_processor()
        named()  # it had put its own in their place
    if sys.argv[1] == "train.py":
        out = Path(sys.argv[3])
        out.mkdir(parents=True, exist_ok=True)
        (out / "how.json").write_text(json.dumps({"family": os.environ.get("FAMILY", "brass"), "loud": bool(os.environ.get("LOUD")), "reach": REACH, "straight": STRAIGHT, "made": os.environ.get("MADE"), "share": os.environ.get("SHARE")}))
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(HERE.parent / "curves" / sys.argv[0])
    runpy.run_path(sys.argv[0], run_name="__main__")
