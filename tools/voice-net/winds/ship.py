"""The winds' part of the game's `artists.toml`, on the processor: what each network and each player between those it learned is told.

    FAMILY=winds STRAIGHT=1 LOUD=1 REACH=24 ship.py PERFORMER KIND=CHECKPOINT,LESSONS.pt,TABLE...  > artists

A kind in `group.BORROWS` has another's performer: FAMILY and PERFORMER are then the lender's.

Four players a kind, no one of the recorded over half (`../brass/group.py shares`); `gain` is left at 0 for who sets them beside the patches.
"""

import sys
from pathlib import Path

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / d) for d in ("brass", "curves")]
import teach  # noqa: E402  # isort: skip
import group  # noqa: E402
from phrases import SINGERS  # noqa: E402

HIGHEST = {"clarinet": 94.0, "flute": 97.0, "oboe": 92.0, "bassoon": 74.0, "horn": 77.0}  # learned to 93, 95, 92, 74 and 77; the few notes past it in our pieces were played and lie on their keys
# [key, dB on the breath]: where the network breathes too loudly under its low partials (`../brass/sweep.py`, `../brass/hiss.py`)
BREATH = {"horn": [[44.0, -10.0], [52.0, 0.0]]}
UNCALMED = {"bassoon"}  # those whose held notes need no calming of the tone
row = lambda v, n=4: str([round(float(x), n) for x in v])


def middle(takes):
    of = lambda name: float(torch.cat([t[name][(t["unlike"] < 0.5) & (t["level"] > t["level"].max() - 25)] for t in takes]).median())
    return np.array([of("level"), of("bright")])


def main(performer, *kinds):
    who = torch.load(performer, map_location="cpu", weights_only=True)["who.weight"].numpy()
    for word in kinds:
        kind, files = word.split("=")
        checkpoint, lessons, table = files.split(",")
        state = torch.load(checkpoint, map_location="cpu")
        names = list(state["singers"])
        seat = next(v for k, v in state["net"].items() if "who" in k and k.endswith("weight") and len(names) in v.shape).numpy()
        seat = seat if seat.shape[0] == len(names) else seat.T
        learned = [t for t in torch.load(f"{lessons}.0", map_location="cpu") if t["part"] == "train"]
        middles = {n: middle([t for t in learned if t["singer"] == n]) for n in group.PLACES[kind]}
        by, up = group.BORROWS.get(kind, (kind, 0))
        manner = [int(k in (teach.KINDS.index(by), 6)) for k in range(14)]
        told = [float(v) for v in Path(table).read_text().split(",")]
        print(f"\n[lessons.{kind}]\nrest = {row(state['rest'].flatten())}\nspeed = {state.get('speed', 0.0)}\nbreath = {BREATH.get(kind, [[45.0, 0.0], [52.0, 0.0]])}\ncalm = [[45.0, 1.0], [52.0, 1.0]]")
        print(f"{'' if kind in UNCALMED else '# held notes' + chr(39) + ' tone calmed over 150 ms to either side' + chr(10)}manner = {manner}\nbrighter = {teach.BRIGHTER.get(kind, 0.0)}\nstray = {group.FREE}\nloud = -4.8")
        print(f"dynamics = [{', '.join(row(r, 1) for r in zip(group.MARKS, group.DYNAMIC, told))}]")
        dice, other = np.random.default_rng(1), np.random.default_rng(2)
        for k in range(4):
            place = group.shares(k, group.PLACES[kind], dice, group.WEIGHT.get(kind))
            share = {n: v / sum(place.values()) for n, v in place.items()}
            assert max(share.values()) <= 0.501
            lent = group.shares(k, group.PLACES[by], other, group.WEIGHT.get(by)) if up else share
            lent = {n: v / sum(lent.values()) for n, v in lent.items()}
            assert max(lent.values()) <= 0.501
            mean = sum(v * middles[n] for n, v in share.items())
            print(f"\n[[artist]]\nid = \"{kind}s\"\nlessons = \"{kind}\"\nvoice = {row(sum(v * seat[names.index(n)] for n, v in share.items()))}\nperformer = {row(sum(v * who[SINGERS.index(n)] for n, v in lent.items()))}")
            print(f"size = {float(dice.uniform(0.98, 1.02)):.3f}\nusual = [{', '.join([row(mean, 2)] * 5)}]\nhighest = {HIGHEST[kind]}\n{f'higher = {up}.0{chr(10)}' if up else ''}breath = 0.0\napart = 0.0\ngain = 0.0")


if __name__ == "__main__":
    main(*sys.argv[1:])
