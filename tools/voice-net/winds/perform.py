"""Curves for whole takes by a performer of `teach.py` (FAMILY=winds or brass), one draw, as drawn: no rule corrects them. It is told what a score would tell (`teach.as_scored`), not each note's real loudness.

    perform.py draw RUN SHARED SEED FOLDER ID...              FOLDER/ID.curves.npz for `../clarinet/calm.py play --curves`
    perform.py loud RUN SHARED PLAYER=SHARE,... ID...         how these takes change when told -7, 0 and 10.5 dB
"""

import csv
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "curves")]
import teach  # noqa: E402
from judge import frames, open_net, perform  # noqa: E402

import phrases  # noqa: E402


def takes(shared, ids):
    for row in csv.DictReader(open(Path(shared) / "split.csv")):
        if row["id"] in ids:
            yield row["id"], list(phrases.of_take(row, Path(shared)))


def told(p, loud=None):
    """The breath as it is asked for, and the loudness laid on after."""
    score, own = teach.as_scored(p)
    if loud is not None:
        own = np.full(len(p.notes), float(loud))
        score = teach.asked(p, own, how=teach.written(p.notes))
    new = phrases.Phrase(p.id, p.part, p.group, p.singer, p.notes, score, p.now, p.curves, p.begin)
    new.loud, new.base = own, p.base
    return new


def middles(p, x):
    """Each note's pitch off its key, loudness and brightness, of the frames held."""
    return np.array([[np.median(x[int(a + 0.35 * (b - a)) : int(a + 0.8 * (b - a)) + 2, k]) - (key if k == 0 else 0) for k in range(3)] for a, b, key in p.notes])


def draw(run, shared, seed, folder, *ids):
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    for take, of in takes(shared, ids):
        of = [told(p) for p in of]
        net = open_net(run, of[0].score.shape[1], "cpu")
        length = len(np.load(Path(shared) / "curves" / f"{take}.npz")["key"])
        x = np.stack([np.zeros(length), np.full(length, -30.0), np.zeros(length)], 1)
        sounds, off = np.zeros(length, bool), []
        for k, p in enumerate(of):
            got = frames(teach.whole(p, perform(net, [p], 1000 * int(seed) + k, 1.0, "cpu")[0]))
            a = round(100 * p.begin)
            got = got[: length - a]
            x[a : a + len(got)], sounds[a : a + len(got)] = got, True
            off.append(middles(p, got))
        held = np.flatnonzero(sounds)
        for k in (0, 2):
            x[:, k] = np.interp(np.arange(length), held, x[held, k])
        x[:, 0] += json.loads((Path(shared) / "scores" / f"{take}.json").read_text())["tuning"]
        np.savez(folder / f"{take}.curves.npz", x=x)
        far = np.abs(np.concatenate(off)[:, 0])
        print(take, len(far), "notes; off the key, middle", round(float(np.median(far)), 3), "nine tenths", round(float(np.quantile(far, 0.9)), 2), "the furthest", round(float(far.max()), 2), "over half", int((far > 0.5).sum()))


def loud(run, shared, place, *ids):
    import torch

    place = {k: float(v) for k, v in (s.split("=") for s in place.split(","))}
    rows = {}
    for _, of in takes(shared, ids):
        for dB in (-7.0, 0.0, 10.5):
            asked = [told(p, dB) for p in of]
            net = open_net(run, asked[0].score.shape[1], "cpu")
            who = sum(v * net.who(torch.tensor([phrases.SINGERS.index(n)])).detach() for n, v in place.items())
            got = perform(net, asked, 1, 1.0, "cpu", who)
            rows.setdefault(dB, []).append(np.concatenate([middles(p, frames(teach.whole(p, x))) - [0, 1, 0] * p.base[:, None] for p, x in zip(asked, got)]))
    for dB, got in rows.items():
        got = np.concatenate(got)
        print("told", dB, "dB: loud, over the usual at the key", np.median(got[:, 1]).round(1), "bright", np.median(got[:, 2]).round(1), "pitch off", np.median(np.abs(got[:, 0])).round(3))


if __name__ == "__main__":
    {"draw": draw, "loud": loud}[sys.argv[1]](*sys.argv[2:])
