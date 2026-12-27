"""The performer of `../curves` for players in place of singers: the same network, the same training, other names.

    teach.py train.py SHARED OUT --seed 1 ...        its own words after the script's name
    teach.py judge.py SHARED val OUT ... --only v

Without a graphics card it runs on the processor (`CPU=1`). With `MORE=6` train.py hears of each lesson six more, each at
another key (3 semitones either way) and another pace (8 % either way), its loudness and brightness moving up to a quarter
more or less (`SIZE=0.25`): half an hour of playing is few lessons. With `MARKS=1` it is told how loud each note is written (`told`). With `LAID=0.5` too it is never told how far
a long note rises or swings, only of that share of them that a line is laid on, which is taken out of the curves (`asked` tells a player the same). With `REACH=24` leaps are told, and its own distance from the note heard, up to so many semitones (`reaching`). With `OWN=1` a lesson begins on its own first note, and not on the one before, which still sounds.
"""

import os
import runpy
import sys
from pathlib import Path

CURVES = Path(__file__).resolve().parent.parent / "curves"
sys.path.insert(0, str(CURVES))
import phrases  # noqa: E402
from marks import LOUD, course, flat, leaning, measured, played, told, written  # noqa: E402, F401

# In place, for `net.py` and `train.py` take the lists themselves. As long as the singers' own, so weights fit.
PLAYERS = ["v1", "v2", "c1", "cP5", "cP6", "cP10", "o1"]
phrases.SINGERS[: len(PLAYERS)] = PLAYERS
phrases.VOWELS[:3] = ["violin", "clarinet", "oboe"]
phrases.MANNERS[:2] = ["normal", "exaggerated"]


def between(t, curves, reach=6):
    """The curves at the places t between their steps, by Lanczos. Straight lines would take a twentieth off a vibrato's depth and a twelfth off the swing of the loudness, and
    performers taught by such copies play that much too even. Nowhere past the four steps about, or it rings where a note begins."""
    import numpy as np

    k = np.floor(t).astype(int)[:, None] + np.arange(1 - reach, reach + 1)
    far = t[:, None] - k
    weight = np.sinc(far) * np.sinc(far / reach)
    near = curves[np.clip(k, 0, len(curves) - 1)]
    four = near[:, reach - 2 : reach + 2]
    return np.clip((near * weight[..., None]).sum(1) / weight.sum(1)[:, None], four.min(1), four.max(1))


REACH = float(os.environ.get("REACH", 0))  # semitones: how wide a leap is told, and how far off its note a performer hears itself; 0: 12 and 8, as all were taught up to seed 14


def reaching(far):
    """Wider bounds on both: past them a performer cannot know how far to leap. Inside the old ones every number stays as it was."""
    import net
    import numpy as np
    import torch

    plain, first = phrases.knows, 8  # where the interval to the note before stands; those to the next two follow by fives

    def knows(notes, length, vowel, manner):
        score, now = plain(notes, length, vowel, manner)
        t = np.arange(0, length, phrases.STEP) + (phrases.STEP - 1) / 2
        n = np.clip(np.searchsorted(notes[:, 0], t, side="right") - 1, 0, len(notes) - 1)
        for column, k in ((first, -1), (first + 5, 1), (first + 10, 2)):
            m = np.clip(n + k, 0, len(notes) - 1)
            step = np.where(n + k == m, notes[m, 2] - notes[n, 2], 0)
            assert np.allclose(score[:, column], np.clip(step, -12, 12) / 6)
            score[:, column] = np.clip(step, -far, far) / 6
        return score, now

    def heard(self, last, before, now):
        a, b, c = last, before[0], before[1]
        off = a[..., :1] - now[..., None]
        rest = torch.cat([torch.tanh(off / 0.7), a[..., 1:] / 8, (a - b) / self.moves, ((a - 2 * b + c) / self.moves)[..., :2]], -1)
        return torch.cat([off.clamp(-far, far), rest.clamp(-8, 8)], -1)

    phrases.knows, net.Performer.heard = knows, heard


def how(run):
    """What `how.json` beside a performer's weights says of its lessons."""
    import json

    file = Path(run) / "how.json"
    return json.loads(file.read_text()) if file.exists() else {}


if REACH:  # before anybody takes `knows` by its name
    reaching(REACH)


def more(many, size=0.25):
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
                x = between(t, p.curves) * [1, *dice.uniform(1 - size, 1 + size, 2)] + [up, 0, 0]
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


TOLD = int(os.environ.get("TOLD", 8))  # numbers a step, after what `phrases.knows` gives: 8 loudness, 12 how it is played too, 14 when the next note begins


LAID = os.environ.get("LAID")  # the share of long notes whose rise is taken out; without it a performer is told rise and swing, as the first ones were


def width(run, known):
    """How many numbers a step this performer was told, after the `known` ones."""
    import json

    import torch

    if (own := how(run).get("reach", 0)) != REACH:
        raise SystemExit(f"{run} was taught with REACH={own:g}: play it so")
    leave = torch.load(Path(run) / "best.pt", map_location="cpu", weights_only=True)["leave.weight"]
    return leave.shape[1] - int(json.loads((Path(run) / "run.json").read_text())["hidden"]) - known


STEADY = 5.0  # dB: how far a long note's slow course swings, held as a section; for performers that are told it


def laid(run):
    """Whether this performer was taught with lines laid on, and told of them (`LAID`)."""
    return "laid" in how(run)


def asked(run, notes, length, loud, wide=8, swells=None, swing=STEADY):
    """What this performer is told of these notes: as it was taught, which `how.json` beside its weights says. `swells`: under which notes the score's own course is laid."""
    import numpy as np

    nothing = np.zeros(len(notes))
    if laid(run):
        return told(notes, length, loud, nothing, nothing, wide=wide, printed=np.zeros(len(notes), bool) if swells is None else np.array(swells, bool))
    return told(notes, length, loud, nothing, nothing + swing, wide=wide)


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
                ours = p.group == "made"
                lines = (p.notes[:, 1] - p.notes[:, 0] >= 100) & (dice.random(len(p.notes)) < float(LAID or 0)) & (not ours)
                if LAID is None:
                    x, loud = flat(swung(p.curves, p.notes, dice.uniform(0.1, 1.1)) if k > 1 else p.curves, p.notes, SLOPE)
                else:
                    x, loud = flat(p.curves, p.notes, SLOPE, rise=leaning(p.notes, p.curves[:, 1]) * lines)
                if ours:  # its rules knew nothing of loudness: any mark will do
                    loud = np.repeat(dice.normal(0, 4, len(loud)), 8)[: len(loud)]
                if set(parts) == {"train"}:
                    x = risen(x, p.notes)
                rise, swing = measured(p.notes, x[:, 1])[1:] if LAID is None else np.zeros((2, len(p.notes)))
                score = np.concatenate([p.score, told(p.notes, len(p.now) * phrases.STEP, loud, rise, swing, printed=None if LAID is None else lines, known=k != 1, how=played(p.notes, x), wide=TOLD)], 1)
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
        more(int(os.environ["MORE"]), float(os.environ.get("SIZE", 0.25)))
    if os.environ.get("MARKS"):
        marks()
        widened()
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(CURVES / sys.argv[0])
    if (LAID is not None or REACH) and sys.argv[0].endswith("train.py"):
        import json

        Path(sys.argv[2]).mkdir(parents=True, exist_ok=True)
        (Path(sys.argv[2]) / "how.json").write_text(json.dumps(({"laid": float(LAID)} if LAID is not None else {}) | ({"reach": REACH} if REACH else {})) + "\n")
    runpy.run_path(sys.argv[0], run_name="__main__")
