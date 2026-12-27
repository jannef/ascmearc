"""What our scores ask of the brass: how long, how joined, how high, how loud, how many at once.

    asked.py DUMPS MUSIC      DUMPS/PIECE.txt of `cargo xtask music PIECE --dump`, MUSIC the folder `assets/music`; nothing but Python needed

A note *joined* sounds until the next of its voice begins, or the one before did so with it; *repeated*: the same key struck again within 50 ms of its end.
"""

import sys
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "instruments"))
from asked import patches  # noqa: E402

KINDS = {"horn": "horn", "trumpet": "trumpet", "bass_trumpet": "bass trpt", "trombone": "trombone", "contrabass_trombone": "cb tromb", "wagner_tuba": "Wagner tuba", "bass_wagner_tuba": "Wagner tuba", "tuba": "tuba"}
LONG = [0.13, 0.3, 1.0, 3.0, 1e9]


def read(path):
    """{voice: [(on, off, key, dB)]}, seconds; the loudness with the voice's own gains left out."""
    tempo, names, notes, lanes = [], {}, defaultdict(list), defaultdict(list)
    number = lambda text: float(Fraction(text))
    for line in open(path):
        w = line.split()
        if not w:
            continue
        if w[0] == "tempo":
            tempo.append((number(w[1]), number(w[3])))
        elif w[0] == "channel":
            names["ch" + w[1]] = w[2]
        elif w[0] == "lane" and w[2] == "gain":
            lanes[w[1]].append((number(w[3]), number(w[4][2:]), float(w[5]), float(w[7])))
        elif w[0] == "note":
            on = number(w[2])
            notes[w[4]].append((on, on + number(w[3][1:]), float(w[6]), float(w[7])))
    ends = [t for t, _ in tempo[1:]] + [1e9]
    seconds = lambda at: sum(max(min(at, b) - a, 0) * p for (a, p), b in zip(tempo, ends))
    lane = lambda c, at: next((u + (v - u) * (at - a) / (b - a) for a, b, u, v in lanes[c] if a <= at < b), 0.0)
    return {names[c]: [(seconds(on), seconds(off), key, db + lane(c, on)) for on, off, key, db in sorted(own)] for c, own in notes.items()}


def within(pairs, shares=(0.01, 0.1, 0.5, 0.9, 0.99)):
    """The values that `shares` of the time lie under; pairs of value and time."""
    pairs, out, run = sorted(pairs), [], 0.0
    whole, want = sum(t for _, t in pairs), list(shares)
    for v, t in pairs:
        run += t
        while want and run >= want[0] * whole:
            out.append(round(v, 1))
            want.pop(0)
    return out


def main():
    found = defaultdict(lambda: defaultdict(list))  # kind: piece: notes
    for path in sorted(Path(sys.argv[1]).glob("*.txt")):
        if path.stem == "fixture":
            continue
        plays = patches((Path(sys.argv[2]) / f"{path.stem}.toml").read_text())
        for voice, own in read(path).items():
            kind = KINDS.get(plays.get(voice))
            for i, (on, off, key, db) in enumerate(own if kind else []):
                before = [n for n in own[max(i - 4, 0) : i] if n[0] < on - 0.01]
                after = [n for n in own[i + 1 : i + 5] if n[0] > on + 0.01]
                joined = any(abs(n[1] - on) < 0.01 for n in before) or any(abs(n[0] - off) < 0.01 for n in after)
                again = any(n[2] == key and 0 <= on - n[1] < 0.05 for n in before)
                found[kind][path.stem].append((on, off, key, db, joined, again, voice))
    print(f"{'':14}{'notes':>7}{'min':>6} | {'share of notes by length, %':^36} | joined again | keys (1 10 50 90 99 % of the time) | dB | same key: 2, 3, 4+ players, chord of 2, 3, 4+ (% of the time)")
    print(f"{'':14}{'':>7}{'':>6} | " + "".join(f"{('<' + str(x)) if x < 1e8 else 'longer':>7}" for x in LONG))
    for kind, pieces in sorted(found.items(), key=lambda kv: -sum(n[1] - n[0] for ns in kv[1].values() for n in ns)):
        every = [n for ns in pieces.values() for n in ns]
        time = sum(n[1] - n[0] for n in every)
        shares, low = [], 0
        for top in LONG:
            shares.append(100 * sum(low <= n[1] - n[0] < top for n in every) / len(every))
            low = top
        one, chord, sounding = defaultdict(float), defaultdict(float), 0.0
        for ns in pieces.values():
            cuts = sorted({t for n in ns for t in n[:2]})
            starts, at, on = sorted(ns), 0, []
            for a, b in zip(cuts, cuts[1:]):
                while at < len(starts) and starts[at][0] <= a:
                    on.append(starts[at])
                    at += 1
                on = [n for n in on if n[1] > a]
                keys = [n[2] for n in on]
                if keys:
                    sounding += b - a
                    one[min(max(keys.count(k) for k in keys), 4)] += b - a
                    chord[min(len(set(keys)), 4)] += b - a
        print(f"{kind:14}{len(every):7}{time / 60:6.1f} | " + "".join(f"{s:7.0f}" for s in shares) + f" | {100 * sum(n[4] for n in every) / len(every):4.0f} {100 * sum(n[5] for n in every) / len(every):4.0f}  | {within([(n[2], n[1] - n[0]) for n in every])} | {within([(n[3], n[1] - n[0]) for n in every], (0.1, 0.5, 0.9))} | "
              + " ".join(f"{100 * one[k] / sounding:.0f}" for k in (2, 3, 4)) + " , " + " ".join(f"{100 * chord[k] / sounding:.0f}" for k in (2, 3, 4)))
    print("\nminutes of notes by piece")
    kinds = list(found)
    print(f"{'':32}" + "".join(f"{k:>12}" for k in kinds))
    for p in sorted({p for k in kinds for p in found[k]}):
        print(f"{p:32}" + "".join(f"{sum(n[1] - n[0] for n in found[k][p]) / 60:12.1f}" for k in kinds))


if __name__ == "__main__":
    main()
