"""Scores and curves as the network's numbers: a breath at a time, 50 steps a second."""

import csv
import json
from dataclasses import dataclass
from pathlib import Path

import numpy as np

STEP = 2  # frames of the curves (100 a second) in one step of the network
LEAD, TAIL = 10, 16  # frames sung before a breath's first note and after its last
REST = 15  # frames without a note that part two breaths
FLOOR = -30.0  # dB under the take's own level: less is silence
VOWELS = ["ah", "eh", "ee", "oh", "ooh", "song"]
MANNERS = ["straight", "vibrato", "belt", "slow_forte", "slow_piano", "fast_forte", "fast_piano", "forte", "pp", "messa"]
SINGERS = [f"f{k}" for k in range(1, 10)] + [f"m{k}" for k in range(1, 12)]


@dataclass
class Phrase:
    id: str
    part: str
    group: str
    singer: int
    notes: np.ndarray  # on, off (frames from the phrase's first), key
    score: np.ndarray  # step x what the score knows
    now: np.ndarray  # step: the key of the note it belongs to
    curves: np.ndarray | None  # step x (key, level, bright), of the take less its own middle
    begin: float = 0.0  # the second of the take its first frame is


def breaths(notes):
    """The notes parted at the rests; `notes` in frames."""
    out = [[notes[0]]]
    for note in notes[1:]:
        if note[0] - out[-1][-1][1] >= REST:
            out.append([])
        out[-1].append(note)
    return [np.array(b, float) for b in out]


def knows(notes, length, vowel, manner):
    """What a score knows at each step, and each step's key."""
    t = np.arange(0, length, STEP) + (STEP - 1) / 2
    n = np.clip(np.searchsorted(notes[:, 0], t, side="right") - 1, 0, len(notes) - 1)
    on, off, key = notes.T
    seconds = lambda x: np.stack([np.log1p(np.maximum(x, 0) / 10) / 3, np.minimum(np.maximum(x, 0) / 100, 2)], 1)

    def near(k):
        """The note k on: its interval and length; nothing past the ends."""
        inside = (n + k >= 0) & (n + k < len(notes))
        m = np.clip(n + k, 0, len(notes) - 1)
        step = np.where(inside, key[m] - key[n], 0)
        return [np.stack([inside, np.clip(step, -12, 12) / 6, np.sign(step)], 1), seconds(np.where(inside, off[m] - on[m], 0))]

    one = lambda names, name: np.eye(len(names))[[names.index(name)] * len(t)]
    parts = [
        ((key[n] - 60) / 12)[:, None], seconds(t - on[n]), seconds(off[n] - t), seconds(off[n] - on[n]),
        *near(-1), *near(1), *near(2),
        seconds(t), seconds(notes[-1, 1] - t), ((t < on[0]) | (t > off[-1]))[:, None],
        one(VOWELS, vowel), one(MANNERS, manner),
    ]
    return np.concatenate(parts, 1).astype(np.float32), key[n].astype(np.float32)


def fill(x, ok):
    at = np.flatnonzero(ok)
    return np.interp(np.arange(len(x)), at, x[at])


HISS = 15.0  # dB brighter than the take: no vowel
FAR = 5.0  # semitones past the notes about: no voice goes there, only a pitch misread in a breath or a creak


def about(now, reach):
    """The lowest and highest key within `reach` of each step."""
    pad = np.pad(now, reach, mode="edge")
    near = np.lib.stride_tricks.sliding_window_view(pad, 2 * reach + 1)
    return near.min(1), near.max(1)


def tidy(data, tuning, whole, notes):
    """A take's curves with no gaps: where there is no pitch, or no sound to be bright, straight over. So is
    what a breath's first instant seems to be, before the note has come, and a consonant's hiss."""
    key, level, bright = (data[k].astype(float) for k in ("key", "level", "bright"))
    middle = np.median(level[whole])
    level = np.maximum(level - middle, FLOOR)
    key = key - tuning
    at = np.clip(np.searchsorted(notes[:, 0], np.arange(len(key)), side="right") - 1, 0, len(notes) - 1)
    low, high = about(notes[at, 2], 50)
    after = whole | (np.arange(len(key)) - notes[at, 1] < TAIL) & (np.arange(len(key)) >= notes[0, 0])
    key = fill(key, (level > FLOOR) & (key > low - FAR) & (key < high + FAR) & after)
    heard = level > -22
    bright = bright - np.median(bright[whole & heard])
    return np.stack([key, level, fill(bright, heard & (bright < HISS))], 1)


def of_take(row, shared):
    score = json.loads((shared / "scores" / f"{row['id']}.json").read_text())
    data = np.load(shared / "curves" / f"{row['id']}.npz")
    notes = np.array(score["notes"]) * [100, 100, 1]
    sung = np.zeros(len(data["key"]), bool)
    for on, off, _ in notes:
        sung[int(on) : int(off)] = True
    curves = tidy(data, score["tuning"], sung, notes)
    for k, breath in enumerate(breaths(notes)):
        first = max(int(breath[0, 0]) - LEAD, 0)
        last = min(int(breath[-1, 1]) + TAIL, len(curves))
        breath = breath - [first, first, 0]
        x = curves[first:last]
        x = x[: len(x) // STEP * STEP].reshape(-1, STEP, 3).mean(1)
        if breath[-1, 1] - breath[0, 0] < 30:
            continue
        score_, now = knows(breath, len(x) * STEP, score["vowel"], score["manner"])
        yield Phrase(f"{row['id']}#{k}", row["part"], row["group"], SINGERS.index(score["singer"]), breath, score_, now, x.astype(np.float32), first / 100)


def load(shared, parts, only=""):
    """The breaths of the parts; `only`: one singer's (f6), or all women's (f) or men's (m)."""
    shared = Path(shared)
    rows = [r for r in csv.DictReader(open(shared / "split.csv")) if r["part"] in parts and only in (r["singer"], r["singer"][0], "", None)]
    rows = [r for r in rows if (shared / "scores" / f"{r['id']}.json").exists()]
    return [p for r in rows for p in of_take(r, shared)]
