"""A performer of `teach.py` on the kept songs, in the finished sound: movement and starts beside today's (README.md, "The performers of winds and brass").

    kept.py draw RUN SHARED SEED FOLDER ID...       FOLDER/ID.curves.npz for `../clarinet/calm.py play --curves`: told what a score would tell, one draw, as drawn
    kept.py judge PLAYS KIND                        PLAYS/1, PLAYS/2, ...: the draws, played (LAST, ROOT as in `../winds/last.py`)
"""

import csv
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent


def draw(run, shared, seed, folder, *ids):
    sys.path.insert(0, str(HERE))
    import teach
    from between import frames
    from judge import open_net, perform

    folder, shared = Path(folder), Path(shared)
    folder.mkdir(parents=True, exist_ok=True)
    for row in csv.DictReader(open(shared / "split.csv")):
        if row["id"] not in ids:
            continue
        of = list(teach.phrases.of_take(row, shared))
        net = open_net(run, of[0].score.shape[1], "cpu")
        length = len(np.load(shared / "curves" / f"{row['id']}.npz")["key"])
        x = np.stack([np.zeros(length), np.full(length, -30.0), np.zeros(length)], 1)
        sounds = np.zeros(length, bool)
        for p, got in zip(of, perform(net, of, 1000 * int(seed), 1.0, "cpu")):
            got, a = frames(teach.whole(p.score, got)), round(100 * p.begin)
            got = got[: length - a]
            x[a : a + len(got)], sounds[a : a + len(got)] = got, True
        held = np.flatnonzero(sounds)
        for k in (0, 2):
            x[:, k] = np.interp(np.arange(length), held, x[held, k])
        x[:, 0] += json.loads((shared / "scores" / f"{row['id']}.json").read_text())["tuning"]
        np.savez(folder / f"{row['id']}.curves.npz", x=x)


def judge(plays, kind):
    sys.path.insert(0, str(HERE.parent / "winds"))
    import last

    song = last.SOUND[kind]
    was = {"was": last.ROOT / last.WAS_PLAYED[kind]} if kind in last.WAS_PLAYED else {}
    side = "was" if was else "a"
    table = last.heard(song["proof"], kind, song["song"], **was, new=Path(plays))
    bad = last.against(table, "new", side, ["1 movement", "2 starts"], last.NOISE | {"2 starts": 0.1})
    for row in ("1 movement", "2 starts"):
        print(f"{kind} {row.split()[1]}: {table[row]['new']:.2f}, the worst draw {table[row]['new worst']:.2f}; today's {'performer' if was else 'patch'} {table[row][side]:.2f}")
    print(kind, "kept song", "MISSES " + "; ".join(bad) if bad else "PASSES")


if __name__ == "__main__":
    {"draw": draw, "judge": judge}[sys.argv[1]](*sys.argv[2:])
