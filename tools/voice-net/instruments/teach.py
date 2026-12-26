"""The performer of `../curves` for players in place of singers: the same network, the same training, other names.

    teach.py train.py SHARED OUT --seed 1 ...        its own words after the script's name
    teach.py judge.py SHARED val OUT ... --only v

Without a graphics card it runs on the processor (`CPU=1`). With `MORE=6` train.py hears of each lesson six more, each at
another key (3 semitones either way) and another pace (8 % either way), its loudness and brightness moving up to a quarter
more or less: half an hour of playing is few lessons. With `OWN=1` a lesson begins on its own first note, and not on the one before, which still sounds.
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
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(CURVES / sys.argv[0])
    runpy.run_path(sys.argv[0], run_name="__main__")
