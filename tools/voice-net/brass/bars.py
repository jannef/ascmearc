"""Whether a performer keeps its bars on our lines (README.md, "The performers of winds and brass").

    bars.py lines KIND FOLDER           a folder of `group.py play ... --curves`: repeats and notes off the key beside what this instrument's own real players do (`REAL`)
    bars.py soft FOLDER                 soft marks, on the pieces kept aside
    bars.py tell FOLDER [TABLE]         the next table for `group.py --tell`, from lines drawn with TABLE (without it: as marked)
"""

import sys
from pathlib import Path

import numpy as np

MARKS, DYNAMIC = [-13.0, -10.5, -4.8, -1.0, 2.0], [-9.5, -7.0, 0.0, 10.5, 13.0]  # `group.py`
# From the lessons' recordings, learned and validation takes (27.12): the middle half of the gap at repeats of 0.3 to 0.6 s, dB; the share of notes over 0.3 and over 0.5 semitones off at 0.12 to 0.25 s; that over 0.3 from 0.25 s up.
# Too few quick notes of its own (under 40): the family's, or 10 and 6 % for the clarinet, whose own 23 would allow more.
REAL = {"clarinet": ((15, 21), (0.10, 0.06), 0.003), "flute": ((15, 25), (0.065, 0.022), 0.028)}
REAL |= {"horn": ((10, 16), (0.19, 0.11), 0.019), "trumpet": ((10, 20), (0.19, 0.11), 0.013), "trombone": ((15, 22), (0.19, 0.11), 0.034), "tuba": ((12, 21), (0.19, 0.11), 0.102)}


def read(folder):
    """For every note: the piece, length, how far off its key in the middle; for a quick repeat the gap, and where it is lowest."""
    off, gap = [], []
    for file in sorted(Path(folder).glob("*.curves.npz")):
        z, piece = np.load(file), file.name.split("-")[0]
        x, notes = z["x"], z["notes"].astype(float)
        far = lambda a, b, x=x: slice(max(int(a + 0.35 * (b - a)), 0), int(a + 0.8 * (b - a)) + 2)
        for i, (a, b, key) in enumerate(notes):
            held = x[far(a, b)]
            sounds = held[:, 1] > -29
            off.append((piece, b - a, abs(np.median(held[sounds, 0]) - key) if sounds.any() else 9.0))
            if i and notes[i - 1, 2] == key and a - notes[i - 1, 1] <= 15 and b - a <= 30:
                first = max(int(a) - 6, 0)
                near = x[first : int(a) + 7, 1]
                gap.append((b - a, max(np.median(held[:, 1]), np.median(x[far(*notes[i - 1, :2]), 1])) - near.min(), 10 * (first + near.argmin() - a)))
    return off, np.array(gap).reshape(-1, 3)


def lines(kind, folder):
    bad, (off, gap), (between, quick, long) = [], read(folder), REAL[kind]
    keep = lambda ok, what: (print("ok   " if ok else "MISS ", what), bad.append(what) if not ok else None)
    of = lambda least, most: np.array([o for _, seconds, o in off if least <= seconds < most] or [0.0])
    middle, none, at = np.median(gap[:, 1]), np.mean(gap[:, 1] < 3), np.median(gap[:, 2])
    keep(between[0] <= round(middle, 1) <= between[1], f"{len(gap)} repeats under 0.3 s: gap {middle:.1f} dB, {between[0]} to {between[1]} asked")
    keep(none <= 0.12 and abs(at) <= 40, f"{none:.1%} of them under 3 dB, 12 % allowed; lowest at {at:+.0f} ms")
    for what, some in (("0.15 s and shorter, where the lessons are a guess:", gap[gap[:, 0] <= 15]), ("longer:", gap[gap[:, 0] > 15])):
        if len(some):
            print("       ", what, len(some), f"gap {np.median(some[:, 1]):.1f} dB, {np.mean(some[:, 1] < 3):.0%} under 3 dB")
    short, held = of(12, 25), of(25, 1e9)
    keep(np.mean(short > 0.3) <= quick[0] and np.mean(short > 0.5) <= quick[1], f"0.12 to 0.25 s: {len(short)} notes, {np.mean(short > 0.3):.1%} over 0.3 and {np.mean(short > 0.5):.1%} over 0.5, {quick[0]:.1%} and {quick[1]:.1%} allowed")
    keep(np.mean(held > 0.3) <= long, f"0.25 s and longer: {len(held)} notes, {np.mean(held > 0.3):.1%} over 0.3, {long:.1%} allowed")
    keep(not (held >= 1).any(), f"none of them a whole semitone off: {(held >= 1).sum()}")
    brief = of(0, 12)
    print("        under 0.12 s, told only:", len(brief), f"notes, {np.mean(brief > 0.3):.1%} over 0.3, {np.mean(brief > 0.5):.1%} over 0.5")
    for piece in sorted({p for p, *_ in off}):
        here = np.array([o for p, _, o in off if p == piece])
        if np.mean(here > 0.3) > 0.05:
            print(f"        {piece}: {len(here)} notes, {np.mean(here > 0.3):.1%} over 0.3")
    print(kind, "PASSES" if not bad else f"MISSES {len(bad)}")

def dynamics(folder):
    """For every note of 0.15 s or longer: its mark, and the middle dB it is played at."""
    said, got = [], []
    for file in Path(folder).glob("*.curves.npz"):
        z = np.load(file)
        for (a, b, _), mark in zip(z["notes"], z["marks"]):
            if b - a >= 15:
                said.append(mark)
                got.append(np.median(z["x"][int(a + 0.35 * (b - a)) : int(a + 0.8 * (b - a)) + 2, 1]))
    return np.array(said), np.array(got)


def tell(folder, table=None):
    said, got = dynamics(folder)
    table = np.array([float(v) for v in table.split(",")] if table else DYNAMIC)
    keep = np.abs(got - np.interp(said, MARKS, DYNAMIC)) < 12  # not those that never sounded
    said, got = np.clip(said[keep], MARKS[0], MARKS[-1]), got[keep]
    # How far off at each of the five marks, straight between them, by least squares; a mark hardly used stays near its neighbour's.
    base = np.stack([np.interp(said, MARKS, row) for row in np.eye(5)], 1)
    calm = 3 * np.diff(np.eye(5), axis=0)
    off = np.linalg.lstsq(np.concatenate([base, calm]), np.concatenate([got - base @ DYNAMIC, np.zeros(4)]), rcond=None)[0]
    slope = np.clip(np.gradient(off + DYNAMIC, table), 0.5, 1.5)
    new = np.maximum.accumulate(np.clip(table - off / slope, -20, 17) + np.arange(5) * 1e-3)
    print("off at the five marks", off.round(1), "next", ",".join(f"{v:.1f}" for v in new))


def soft(folder):
    said, got = dynamics(folder)
    want, ok = np.interp(said, MARKS, DYNAMIC), True
    for low, high in ((-20, -5), (-5, 0), (0, 6), (6, 20)):
        here = (want >= low) & (want < high)
        if here.sum() >= 20:
            off = np.median((got - want)[here])
            ok &= abs(off) <= 1.5
            print(f"wanted {low} to {high}: {here.sum()} notes, {off:+.1f} dB")
    print("soft marks", "PASS" if ok else "MISS")


if __name__ == "__main__":
    {"lines": lines, "soft": soft, "tell": tell}[sys.argv[1]](*sys.argv[2:])
