"""The performances of the voice search's own excerpts (#4384), for `xtask voice score ... --curves OUT`.

    excerpts.py MANIFEST.csv PART SHARED SUNG OUT

SUNG is a folder of `sound.py --curves`, made of the same takes; each excerpt is cut from its take's performance.
"""

import csv
import json
import sys
from pathlib import Path

import numpy as np

from judge import frames
from phrases import load
from sound import LEAST


def main(manifest, part, shared, sung, out):
    out.mkdir(parents=True, exist_ok=True)
    ids = {r["file"]: r["id"] for r in csv.DictReader(open(shared / "split.csv"))}
    breaths = {}
    for p in load(shared, {"train", "val", "test"}, "f"):
        breaths.setdefault(p.id.split("#")[0], []).append(p)
    lines = [line for line in open(manifest) if not line.startswith("#")]
    for row in csv.DictReader(lines):
        if row["part"] != part:
            continue
        take, first, last = ids[row["file"]], float(row["from"]), float(row["to"])
        tuning = json.loads((shared / "scores" / f"{take}.json").read_text())["tuning"]
        points = []
        for p in breaths[take]:
            x = frames(np.load(sung / f"{p.id}.npz")["asked"])
            points += [(p.begin + k / 100 - first, a + tuning, b, c) for k, (a, b, c) in enumerate(x)]
        points = [q for q in points if 0 <= q[0] <= last - first]
        assert points, row
        # Each excerpt sits at its own middle loudness.
        middle = np.median([q[2] for q in points])
        rows = [(t, a, max(b - middle, LEAST), c) for t, a, b, c in points]
        rows += [(last - first + 0.01, *rows[-1][1:])]
        name = f"{Path(row['file']).stem}@{first:.2f}.csv"
        (out / name).write_text("\n".join(f"{t:.3f},{a:.4f},{b:.3f},{c:.3f}" for t, a, b, c in rows) + "\n")


if __name__ == "__main__":
    a = sys.argv
    main(Path(a[1]), a[2], Path(a[3]), Path(a[4]), Path(a[5]))
