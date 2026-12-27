"""Short notes after wide leaps: under 0.25 s, 8 half-tones and more from the note before, at most half a second after it. How far their second half lies off the key.

    short.py real SHARED...             the real players (learned and validation takes, each take's own tuning taken off), by instrument
    short.py lines FOLDER...            folders of `group.py play ... --curves`
"""

import csv
import json
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np


def off(x, notes):
    """For each note (on, off, key; frames): how far its second half's middle lies off, half-tones; not a number where it never sounded."""
    out = []
    for a, b, key in notes:
        held = x[int(a + 0.5 * (b - a)) : int(a + 0.95 * (b - a)) + 2]
        out.append(np.nanmedian(held) - key if np.isfinite(held).any() else np.nan)
    return np.array(out)


def ours(notes):
    """Which notes count, by (length's range)."""
    leap = np.abs(np.diff(notes[:, 2], prepend=notes[0, 2])) >= 8
    near = notes[:, 0] - np.concatenate([[-1e9], notes[:-1, 1]]) <= 50
    long = notes[:, 1] - notes[:, 0]
    return [(name, leap & near & (long >= low) & (long < high)) for name, low, high in (("under 0.12 s", 0, 12), ("0.12 to 0.25 s", 12, 25))]


def show(name, found):
    for what, v in found.items():
        v = np.array(v)
        print(f"{name:28} {what:15} {len(v):5} notes: over 0.3 {np.mean(v > 0.3):6.1%}, over 0.5 {np.mean(v > 0.5):6.1%}, over 1 {np.mean(v > 1):6.1%}; never sounded {np.mean(v == 9):.1%}")


def main(what, *folders):
    if what == "lines":
        for folder in folders:
            found = defaultdict(list)
            for file in sorted(Path(folder).glob("*.curves.npz")):
                z = np.load(file)
                notes, x = z["notes"].astype(float), z["x"]
                far = np.abs(off(np.where(x[:, 1] > -29, x[:, 0], np.nan), notes))
                for name, which in ours(notes):
                    found[name] += list(np.nan_to_num(far[which], nan=9.0))
            show("/".join(Path(folder).parts[-3:]), found)
        return
    found = defaultdict(lambda: defaultdict(list))
    for shared in map(Path, folders):
        for row in csv.DictReader(open(shared / "split.csv")):
            score = shared / "scores" / f"{row['id']}.json"
            if row["part"] == "test" or not score.exists() or not (shared / "curves" / f"{row['id']}.npz").exists():
                continue
            notes = np.array(json.loads(score.read_text())["notes"])[:, :3].astype(float) * [100, 100, 1]
            far = off(np.load(shared / "curves" / f"{row['id']}.npz")["key"].astype(float), notes)
            far = np.abs(far - np.nanmedian(far))
            for name, which in ours(notes):
                for of in (row["section"], f"all of {shared.name}"):
                    found[of][name] += list(np.nan_to_num(far[which], nan=9.0))
    for of in sorted(found):
        show(of, found[of])


if __name__ == "__main__":
    import warnings

    warnings.simplefilter("ignore", RuntimeWarning)
    main(*sys.argv[1:])
