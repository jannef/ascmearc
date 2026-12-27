"""How far two real takes of one tune lie apart in colour, the least that can be asked of ours.

    floor.py SHARED ID ID...     every pair: the second's notes laid in time on the first's, note by note
"""

import itertools
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import near  # noqa: E402


def main(shared, ids):
    takes = {}
    for id_ in ids:
        notes = np.array(json.loads((shared / "scores" / f"{id_}.json").read_text())["notes"]) * [100, 100, 1]
        takes[id_] = near.bands(np.load(shared / "sound" / f"{id_}.npy").astype(float)), notes.round().astype(int)
    for a, b in itertools.combinations(ids, 2):
        (x, m), (y, n) = takes[a], takes[b]
        same = [(p, q) for p, q in zip(m, n) if p[2] == q[2]] if len(m) == len(n) else []
        if len(same) < 0.9 * len(m):
            print(a, b, "not the same notes")
            continue
        left = np.concatenate([x[p[0] : p[1]] for p, _ in same])
        right = np.concatenate([y[np.linspace(q[0], q[1] - 1, p[1] - p[0]).round().astype(int)] for p, q in same])
        left, right = (np.maximum(z, np.percentile(z.max(1), 90) - 50) for z in (left, right))
        d = left - right
        still = d.mean(0)
        print(f"{a} {b}: in time {np.sqrt(((d - still) ** 2).mean()):.2f}, at rest {np.sqrt(((still - still.mean()) ** 2).mean()):.2f}, all {np.sqrt(((d - d.mean()) ** 2).mean()):.2f} dB")


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2:])
