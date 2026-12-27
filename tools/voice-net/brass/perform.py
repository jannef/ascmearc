"""The brass performer's curves for whole takes from their notes (and, with LOUD=1, their loudness), as it draws them: no rule corrects them.

    perform.py draw RUN SHARED SEED FOLDER ID... [--draws 1]        FOLDER/ID.curves.npz for `../clarinet/calm.py play --curves`; more draws: the truest of them
    perform.py loud RUN SHARED PLAYER=SHARE,...                     how the horn's kept parts change when told -7, 0 and 10.5 dB
"""

import copy
import csv
import json
import os
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
import teach  # noqa: E402
from breath import stray  # noqa: E402
from judge import frames, open_net, perform  # noqa: E402

import phrases  # noqa: E402


def takes(shared, ids):
    for row in csv.DictReader(open(Path(shared) / "split.csv")):
        if row["id"] in ids:
            yield row["id"], list(phrases.of_take(row, Path(shared)))


def middles(p, x):
    """Each note's pitch off its key, loudness and brightness, of the frames held."""
    return np.array([[np.median(x[int(a + 0.35 * (b - a)) : int(a + 0.8 * (b - a)) + 2, k]) - (key if k == 0 else 0) for k in range(3)] for a, b, key in p.notes])


def draw(run, shared, seed, folder, *ids):
    many = int(ids[ids.index("--draws") + 1]) if "--draws" in ids else 1
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    for take, of in takes(shared, ids):
        net = open_net(run, of[0].score.shape[1], "cpu")
        length = len(np.load(Path(shared) / "curves" / f"{take}.npz")["key"])
        x = np.stack([np.zeros(length), np.full(length, -30.0), np.zeros(length)], 1)
        sounds, off = np.zeros(length, bool), []
        for k, p in enumerate(of):
            got = min(perform(net, [p] * many, 1000 * int(seed) + k, 1.0, "cpu"), key=lambda y: stray(p.notes, y))
            got = frames(teach.whole(p.score, got) if os.environ.get("LOUD") else got)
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
        print(take, len(far), "notes; off the key, middle", round(float(np.median(far)), 3), "nine tenths", round(float(np.quantile(far, 0.9)), 2), "the furthest", round(float(far.max()), 2))


def loud(run, shared, place):
    """`place`: the players between whom it stands."""
    import torch

    place = {k: float(v) for k, v in (s.split("=") for s in place.split(","))}
    rows = {}
    for _, of in takes(shared, ["h72", "h73"]):
        net = open_net(run, of[0].score.shape[1], "cpu")
        who = sum(v * net.who(torch.tensor([phrases.SINGERS.index(n)])).detach() for n, v in place.items())
        for told in teach.MARK.values():
            asked = [copy.deepcopy(p) for p in of]
            for p in asked:
                p.score[:, teach.TOLD] = told / 10
            rows.setdefault(told, []).append(np.concatenate([middles(p, frames(teach.whole(p.score, x))) for p, x in zip(asked, perform(net, asked, 1, 1.0, "cpu", who))]))
    for told, got in rows.items():
        got = np.concatenate(got)
        print("told", told, "dB: loud", np.median(got[:, 1]).round(1), "bright", np.median(got[:, 2]).round(1), "pitch off", np.median(np.abs(got[:, 0])).round(3))


if __name__ == "__main__":
    {"draw": draw, "loud": loud}[sys.argv[1]](*sys.argv[2:])
