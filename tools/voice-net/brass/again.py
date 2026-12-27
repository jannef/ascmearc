"""Are the short notes after wide leaps (`short.py`) that land a whole half-tone off always the same ones?

    again.py FOLDER... : FOLDERs of the same lines drawn anew (`group.py play ... --curves`)

For each note that was ever off: in how many sets, its leap, length, what stands before and after it, its mark, and where it lands. Then the whole count with its range (95 %, by Wilson).
"""

import sys
from collections import defaultdict
from pathlib import Path

import numpy as np
from short import off


def between(k, n):
    """The share's 95 % range."""
    z, p = 1.96, k / n
    middle, half = (p + z * z / 2 / n) / (1 + z * z / n), z * np.sqrt(p * (1 - p) / n + z * z / 4 / n / n) / (1 + z * z / n)
    return max(middle - half, 0), middle + half


def main(folders):
    seen, first = defaultdict(list), {}
    for folder in folders:
        for file in sorted(Path(folder).glob("*.curves.npz")):
            z = np.load(file)
            n, x = z["notes"].astype(float), z["x"]
            far = off(np.where(x[:, 1] > -29, x[:, 0], np.nan), n)
            for i in range(1, len(n)):
                leap, rest = n[i, 2] - n[i - 1, 2], n[i, 0] - n[i - 1, 1]
                # Times differ by some 0.03 s from set to set, so a note is known by its place in the line.
                name = file.name[:-12], i
                if abs(leap) >= 8 and name not in first:
                    after = n[i + 1, 2] - n[i, 2] if i + 1 < len(n) else 0
                    first[name] = leap, after, z["marks"][i], n[i, 0] / 100, n[i, 2]
                if abs(leap) >= 8:
                    seen[name].append((n[i, 1] - n[i, 0], rest, far[i]))
    for what, low, high in (("0.12 to 0.25 s", 12, 25), ("under 0.12 s", 0, 12)):
        notes = {}
        for name, all_ in seen.items():
            all_ = np.array(all_)
            if low <= np.median(all_[:, 0]) < high and np.median(all_[:, 1]) <= 50:
                notes[name] = all_
        if not notes:
            continue
        every = np.concatenate([a[:, 2] for a in notes.values()])
        every = np.where(np.isfinite(every), np.abs(every), 9)
        print(f"== {what}: {len(notes)} notes, {len(every)} times played")
        for over in (0.3, 1.0):
            k, (a, b) = int((every > over).sum()), between((every > over).sum(), len(every))
            print(f"   over {over}: {k}, {k / len(every):.1%} (95 %: {a:.1%} to {b:.1%})")
        bad = {name: a for name, a in notes.items() if (np.nan_to_num(np.abs(a[:, 2]), nan=9) > 1).any()}
        often = np.array([(np.nan_to_num(np.abs(a[:, 2]), nan=9) > 1).sum() for a in notes.values()])
        # By chance alone every note would share the misses alike.
        print(f"   ever a half-tone off: {len(bad)} of {len(notes)} notes; the misses by note: {sorted(often[often > 0], reverse=True)}")
        dice = np.random.default_rng(0)
        alike = [np.count_nonzero(np.bincount(dice.integers(0, len(notes), often.sum()), minlength=len(notes))) for _ in range(2000)]
        print(f"   by chance alone the {often.sum()} misses would fall on {np.quantile(alike, 0.025):.0f} to {np.quantile(alike, 0.975):.0f} notes")
        for name, a in sorted(bad.items(), key=lambda b: -np.mean(np.nan_to_num(np.abs(b[1][:, 2]), nan=9) > 1)):
            leap, after, mark, at, key = first[name]
            miss = np.nan_to_num(np.abs(a[:, 2]), nan=9) > 1
            lands = ["silent" if not np.isfinite(v) else f"{v:+.1f} ({-v / leap:.0%} of the way short)" for v in a[miss, 2]]
            joined = "slurred" if np.median(a[:, 1]) <= 2 else f"{10 * np.median(a[:, 1]):.0f} ms after"
            print(f"   {miss.sum()}/{len(a)} {name[0]} {at:.1f} s, key {key:.0f}: leap {leap:+.0f}, {10 * np.median(a[:, 0]):.0f} ms, {joined}, then {after:+.0f}, mark {mark:.1f}: {', '.join(lands[:6])}")


if __name__ == "__main__":
    main(sys.argv[1:])
