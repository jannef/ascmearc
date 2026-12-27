"""Lessons with quick notes after wide leaps from other instruments' music, moved to a brass player's keys. The brass's own recordings hold hardly any (README, "Leaps from others' music").

    FAMILY=brass LOUD=1 REACH=24 moved.py take SHARED SECTION OUT.npz             the places in real music: up to three notes before and after, and the way of the pitch at every change
    FAMILY=brass LOUD=1 REACH=24 ASIDE=1 moved.py make SHARED LINES.npz OUT.npz COUNT SEED PLACES.npz...     LINES.npz (`quick.py`) with COUNT more

What is taken over is when the notes come, their steps, and how the pitch goes from one to the next. All else is the new player's own, as in `quick.py`: how loud, how bright, how the tone dips at a change, how a held note moves
(a violin's vibrato does not come along). A place whose notes aren't within half a half-tone of their keys is left out.
"""

import csv
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import quick  # noqa: E402  # first: it sees to the names
import teach  # noqa: E402
from phrases import LEAD, breaths, load  # noqa: E402

AROUND = 3


def take(shared, section, out):
    shared, found, seen = Path(shared), [], 0
    for row in csv.DictReader(open(shared / "split.csv")):
        if row["section"] != section or row["part"] != "train" or teach.single(row["id"]):
            continue
        score = json.loads((shared / "scores" / f"{row['id']}.json").read_text())
        key = np.load(shared / "curves" / f"{row['id']}.npz")["key"].astype(float) - score.get("tuning", 0.0)
        for b in breaths(np.array([n[:3] for n in score["notes"]], float) * [100, 100, 1]):
            middle = [np.nanmedian(key[int(a + 0.25 * (z - a)) : int(a + 0.8 * (z - a)) + 2]) if z - a >= 6 else np.nan for a, z, _ in b]
            for i in teach.leaps(b):
                seen += 1
                u = slice(max(i - AROUND, 0), min(i + AROUND + 1, len(b)))
                notes, own = b[u], np.array(middle[u])
                if not np.all(np.abs(own - notes[:, 2]) < 0.5):
                    continue
                ways = np.full((len(notes), 2 * quick.SIDE + 1), np.nan)
                for j in range(len(notes) - 1):
                    if notes[j + 1, 2] == notes[j, 2] or notes[j + 1, 0] - notes[j, 1] >= 15:
                        continue
                    at, before, after = notes[j + 1, 0], *(np.diff(notes[k, :2])[0] / 2 / 2 for k in (j, j + 1))  # halves of the notes, in steps
                    far = np.arange(-quick.SIDE, quick.SIDE + 1) * 1.0
                    t = at + 2 * far * np.where(far < 0, min(1, before / quick.SIDE), min(1, after / quick.SIDE))
                    fine = np.flatnonzero(np.isfinite(key[int(notes[j, 0]) : int(notes[j + 1, 1])])) + int(notes[j, 0])
                    ways[j] = np.clip((np.interp(t, fine, key[fine]) - own[j]) / (own[j + 1] - own[j]), 0, 1)
                    if ways[j, 0] > 0.1 or ways[j, -1] < 0.9:
                        ways[j] = np.nan
                if np.isfinite(ways[i - u.start - 1, 0]):  # the leap itself must have a way
                    found.append(np.column_stack([notes - [notes[0, 0], notes[0, 0], 0], ways]).astype(np.float32))
    np.savez(out, *found)
    print(section, seen, "quick notes after wide leaps in music,", len(found), "taken")


def make(shared, lines, out, count, seed, *places):
    dice = np.random.default_rng(int(seed))
    have, usual = quick.pieces(load(shared, {"train"}))
    some = [p for file in places for p in np.load(file).values()]
    kinds = sorted({k for _, k in usual})
    often = np.array([quick.MOST.get(teach.KINDS[k], 1) for k in kinds], float)
    new, tries = list(np.load(lines).values()), 0
    while tries < int(count):
        kind = int(dice.choice(kinds, p=often / often.sum()))
        low, high = quick.RANGE[teach.KINDS[kind]]
        place = some[dice.integers(len(some))].astype(float)
        notes = place[:, :3].copy()
        if np.ptp(notes[:, 2]) > high - low:
            continue
        tries += 1
        notes[:, 2] += dice.integers(low - notes[:, 2].min(), high - notes[:, 2].max() + 1)
        notes[:, :2] = notes[:, :2] * float(np.exp(dice.uniform(np.log(0.8), np.log(1.4)))) + LEAD
        player = int(dice.choice(sorted(p for p, k in usual if k == kind)))
        given = {j: place[j, 3:] for j in range(len(notes)) if np.isfinite(place[j, 3])}
        x = quick.play(notes, player, kind, have, usual, dice, given)
        mark = np.full(len(notes), dice.uniform(-13, 14))
        new.append(np.concatenate([[[len(notes), player, kind]], notes, np.stack([mark] * 3, 1), x]).astype(np.float32))
    np.savez(out, *[new[i] for i in dice.permutation(len(new))])
    print(len(new), "lines,", count, "of them moved, from", len(some), "places")


if __name__ == "__main__":
    {"take": take, "make": make}[sys.argv[1]](*sys.argv[2:])
