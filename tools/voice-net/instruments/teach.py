"""The performer of `../curves` for players in place of singers: the same network, the same training, other names.

    teach.py train.py SHARED OUT --seed 1 ...        its own words after the script's name
    teach.py judge.py SHARED val OUT ... --only v

Without a graphics card it runs on the processor (`CPU=1`). With `MORE=6` train.py hears of each lesson six more, each at
another key (3 semitones either way) and another pace (8 % either way), its loudness and brightness moving up to a quarter
more or less: half an hour of playing is few lessons. With `MARKS=1` it is told how loud each note is written (`told`). With `OWN=1` a lesson begins on its own first note, and not on the one before, which still sounds.
"""

import os
import runpy
import sys
from pathlib import Path

CURVES = Path(__file__).resolve().parent.parent / "curves"
sys.path.insert(0, str(CURVES))
import phrases  # noqa: E402

# In place, for `net.py` and `train.py` take the lists themselves. As long as the singers' own, so weights fit.
PLAYERS = ["v1", "v2", "c1", "cP5", "cP6", "cP10", "o1"]
phrases.SINGERS[: len(PLAYERS)] = PLAYERS
phrases.VOWELS[:3] = ["violin", "clarinet", "oboe"]
phrases.MANNERS[:2] = ["normal", "exaggerated"]


def more(many):
    """`phrases.load`, whose lessons come in `many` more shapes."""
    import numpy as np

    plain = phrases.load

    def load(shared, parts, only=""):
        out = plain(shared, parts, only)
        if set(parts) != {"train"}:
            return out
        dice = np.random.default_rng(7)
        for p in list(out):
            vowel = phrases.VOWELS[int(p.score[0, -10 - len(phrases.VOWELS) : -10].argmax())]
            manner = phrases.MANNERS[int(p.score[0, -10:].argmax())]
            for _ in range(many):
                up, pace = int(dice.integers(-3, 4)), dice.uniform(0.92, 1.08)
                notes = p.notes * [pace, pace, 1] + [0, 0, up]
                count = int(len(p.now) * pace)
                score, now = phrases.knows(notes, count * phrases.STEP, vowel, manner)
                t = np.arange(count) / pace
                x = np.stack([np.interp(t, np.arange(len(p.curves)), c) for c in p.curves.T], 1) * [1, *dice.uniform(0.75, 1.25, 2)] + [up, 0, 0]
                out.append(phrases.Phrase(p.id, p.part, p.group, p.singer, notes, score, now, x.astype(np.float32), p.begin))
        return out

    phrases.load = load


def own():
    """`phrases.load`, whose breaths begin on their own first note's pitch."""
    import numpy as np

    plain = phrases.load

    def load(*asked):
        out = plain(*asked)
        for p in out:
            on = round(p.notes[0, 0] / phrases.STEP)
            near = np.flatnonzero(np.abs(p.curves[on : on + 4, 0] - p.notes[0, 2]) < 0.6)
            come = on + (near[0] if len(near) else 3)
            p.curves[:come, 0] = p.curves[come, 0] if len(near) else p.notes[0, 2]
        return out

    phrases.load = load


TOLD = 8  # numbers a step, after what `phrases.knows` gives


def told(notes, length, loud, rise, swing, known=True):
    """The marks at each step of 0.02 s: the note's loudness, whether it is known, rise, swing (dB / 8), whether these are, and the loudness of the note before and the next two."""
    import numpy as np

    out = np.zeros((len(range(0, length, phrases.STEP)), TOLD), np.float32)
    if not known:
        return out
    t = np.arange(0, length, phrases.STEP) + (phrases.STEP - 1) / 2
    n = np.clip(np.searchsorted(notes[:, 0], t, side="right") - 1, 0, len(notes) - 1)
    long = notes[n, 1] - notes[n, 0] >= 100
    at = lambda k: np.where((n + k >= 0) & (n + k < len(notes)), loud[np.clip(n + k, 0, len(notes) - 1)], loud[n])
    return np.stack([loud[n] / 8, 1 + 0 * t, rise[n] / 8 * long, swing[n] / 8 * long, long, at(-1) / 8, at(1) / 8, at(2) / 8], 1).astype(np.float32)


def measured(notes, level):
    """Each note's loudness (upper quarter of tenths of a second), rise and swing, from its curve, 50 steps a second."""
    import numpy as np

    out = []
    for on, off, _ in notes / [phrases.STEP, phrases.STEP, 1]:
        x = level[int(on) : max(int(off), int(on) + 2)]
        wide = min(5, len(x))
        tenths = 10 * np.log10(np.convolve(10 ** (x / 10), np.ones(wide) / wide, "valid"))
        slow = np.convolve(x[5:-5], np.hanning(23)[1:-1] / np.hanning(23).sum(), "valid") if len(x) >= 50 else np.zeros(3)
        third = max(len(slow) // 3, 1)
        out.append([np.quantile(tenths, 0.75 if len(x) > 15 else 1), slow[-third:].mean() - slow[:third].mean(), np.ptp(slow)])
    return np.array(out).T


LOUD = 3.0  # dB: where every note's upper quarter lies once its mark is taken away


def course(notes, loud, length, rate, glide=0.12):
    """The written loudness over time, `rate` steps a second: one number over a note but `glide` s at either side, where it goes straight to the next one's."""
    import numpy as np

    at, of = [], []
    for (on, off, _), mark in zip(notes / [100, 100, 1], loud):
        inner = [on + glide, off - glide] if off - on > 4 * glide else [(on + off) / 2]
        at, of = at + inner, of + [mark] * len(inner)
    return np.interp((np.arange(length) + 0.5) / rate, at, of)


def astray(notes, x, free=1.5, worth=4.0, most=10.0):
    """As `breath.stray`, for loudness: how far a breath's notes lie from their marks beyond `free` dB, and how far long ones swing beyond `most`; `worth` dB counted as a semitone."""
    import numpy as np

    loud, _, swing = measured(notes, x[:, 1])
    return float((np.maximum(0, np.abs(loud - LOUD) - free) + np.maximum(0, swing - most)).sum() / worth)


def marks(many=3):
    """`phrases.load` with the marks. As the network hears its pitch from the written one, so its loudness: the lessons' curves are less the notes' measured
    loudness (and less the treble that goes with it), and playing adds the written one (`course`). Each lesson also `many` times with its long notes steadier or livelier, and once with nothing told."""
    import numpy as np

    plain = phrases.load

    def flat(x, notes):
        x, all_ = x.copy(), np.zeros(len(notes))
        for _ in range(4):
            loud = measured(notes, x[:, 1])[0] - LOUD
            less = np.where(x[:, 1] > -25, course(notes, loud, len(x), 50), 0)
            x[:, 1] -= less
            x[:, 2] -= SLOPE * less
            all_ += loud
        return x, all_

    def swung(x, notes, share):
        """The slow course of the long notes `share` times as wide."""
        x, more = x.copy(), np.zeros(len(x))
        for on, off, _ in notes:
            a, b = int(on / phrases.STEP) + 5, min(int(off / phrases.STEP) - 5, len(x))
            if b - a >= 40:
                slow = np.convolve(np.pad(x[a:b, 1], 10, mode="edge"), np.hanning(23)[1:-1] / np.hanning(23).sum(), "valid")
                more[a:b] = (share - 1) * (slow - slow.mean()) * np.minimum(1, np.minimum(np.arange(b - a), np.arange(b - a)[::-1]) / 8)
        x[:, 1] += more
        x[:, 2] += SLOPE * more
        return x

    def risen(x, notes):
        """The breath begins with its own first note: what sounds before it in the recording is the one before."""
        t = (np.arange(len(x)) + 0.5) * phrases.STEP / 100
        x[:, 1] = np.minimum(x[:, 1], LOUD + 3 - 24 * (1 - np.clip((t - notes[0, 0] / 100 + 0.05) / 0.08, 0, 1)))
        return x

    def load(shared, parts, only=""):
        out, dice = [], np.random.default_rng(11)
        lessons = plain(shared, parts, only)
        if (path := os.environ.get("MADE")) and set(parts) <= {"train", "val"}:  # notes, then curves: `made.py`; one in ten is for the exam
            made, train = [], set(parts) == {"train"}
            for k, m in enumerate(np.load(path, allow_pickle=False).values()):
                if (k % 10 == 9) == train:
                    continue
                n = int(m[0, 0])
                notes, x = m[1 : n + 1].astype(float), m[n + 1 :]
                score, now = phrases.knows(notes, len(x) * phrases.STEP, "violin", "normal")
                made.append(phrases.Phrase(f"made#{k}", "train", "made", k % 2, notes, score, now, x))
            # Of all that is learned from, SHARE of the time.
            long = lambda some: sum(len(p.now) for p in some)
            share = float(os.environ.get("SHARE", 0.15))
            lessons = lessons + made * (max(1, round(share / (1 - share) * (2 + many) * long(lessons) / long(made))) if train else 1)
        for p in lessons:
            for k in range(1 if p.group == "made" else 2 + many if set(parts) == {"train"} else 1):
                x, loud = flat(swung(p.curves, p.notes, dice.uniform(0.1, 1.1)) if k > 1 else p.curves, p.notes)
                if p.group == "made":  # its rules knew nothing of loudness: any mark will do
                    loud = np.repeat(dice.normal(0, 4, len(loud)), 8)[: len(loud)]
                if set(parts) == {"train"}:
                    x = risen(x, p.notes)
                score = np.concatenate([p.score, told(p.notes, len(p.now) * phrases.STEP, loud, *measured(p.notes, x[:, 1])[1:], known=k != 1)], 1)
                out.append(phrases.Phrase(p.id, p.part, p.group, p.singer, p.notes, score, p.now, x.astype(np.float32), p.begin))
        return out

    phrases.load = load


SLOPE = -0.3  # dB brighter a decibel louder, from note to note (two violinists: -0.36, -0.21)


def widened():
    """Weights of a performer that was told less fit one that is told more: what is new counts for nothing at first."""
    import net
    import torch

    plain = net.Performer.load_state_dict

    def fit(self, state, *a, **k):
        old, new = state["enter.weight"], self.enter.weight
        if (more := new.shape[1] - old.shape[1]) > 0:
            score = self.leave.weight.shape[1] - self.rnn.hidden_size - more
            nothing = lambda w: torch.zeros(len(w), more, device=w.device)
            state = dict(state)
            state["enter.weight"] = torch.cat([old[:, :score], nothing(old), old[:, score:]], 1)
            state["leave.weight"] = torch.cat([state["leave.weight"], nothing(state["leave.weight"])], 1)
        return plain(self, state, *a, **k)

    net.Performer.load_state_dict = fit


def on_processor():
    """`cuda` read as `cpu` by the scripts, which name it."""
    import torch

    torch.cuda.set_per_process_memory_fraction = lambda *_: None
    many = int(os.environ.get("CPU", "4"))
    torch.set_num_threads(many)
    torch.set_num_threads = lambda *_: None  # train.py asks for one
    torch.set_num_threads = lambda _: None

    def swap(of):
        def do(self, *a, **k):
            a = tuple("cpu" if x == "cuda" else x for x in a)
            return of(self, *a, **{n: "cpu" if x == "cuda" else x for n, x in k.items()})
        return do

    torch.nn.Module.to = swap(torch.nn.Module.to)
    make = torch.tensor
    torch.tensor = lambda *a, **k: make(*a, **{n: "cpu" if x == "cuda" else x for n, x in k.items()})
    load = torch.load
    torch.load = lambda *a, **k: load(*a, **{**k, "map_location": "cpu"})
    whole = torch.Generator
    torch.Generator = lambda device="cpu": whole("cpu")


if __name__ == "__main__":
    if os.environ.get("CPU"):
        on_processor()
    if os.environ.get("OWN"):
        own()
    if os.environ.get("MORE"):
        more(int(os.environ["MORE"]))
    if os.environ.get("MARKS"):
        marks()
        widened()
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(CURVES / sys.argv[0])
    runpy.run_path(sys.argv[0], run_name="__main__")
