"""The takes of two folders as lessons for `../singer/train.py`. Needs ../singer's Python and a graphics card; apart from `brass.py`, for ../singer and ../curves each have a `measure`.

    lessons.py LESSONS.pt.0 KIND,... TIMES PHRASES NOTES     the horn's phrases TIMES over
"""

import csv
import sys
from pathlib import Path

import torch

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "clarinet"), str(HERE.parent / "instruments")]
import voice  # noqa: E402
from calm import by_curve  # noqa: E402


def lessons(out, kinds, times, *folders):
    every = []
    for folder in folders:
        folder = Path(folder)
        for kind in kinds.split(","):
            if kind not in {r["section"] for r in csv.DictReader(open(folder / "split.csv"))}:
                continue
            voice.lessons(folder, folder / "split.csv", str(out) + ".part", kind)
            got = [by_curve(t, folder) for t in torch.load(str(out) + ".part.0")]
            every += got
            if kind == "horn" and folder == Path(folders[0]):
                every += [t for t in got if t["part"] == "train"] * (int(times) - 1)
    Path(str(out) + ".part.0").unlink()
    # The trainer wants something to watch: two learned takes again. It decides nothing, the steps are fixed.
    every += [t | {"id": t["id"] + "-watched", "part": "val"} for t in [t for t in every if t["part"] == "train" and t["singer"] == "h11"][:2]]
    torch.save(every, out)
    for player in sorted({t["singer"] for t in every}):
        print(player, round(sum(len(t["sound"]) for t in every if t["singer"] == player and t["part"] == "train") / voice.RATE / 60, 1), "minutes heard")


if __name__ == "__main__":
    lessons(*sys.argv[1:])
