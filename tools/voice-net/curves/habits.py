"""Whether singers have habits of their own: each habit's spread between singers beside one singer's own from take
to take (`HABITS.md`, question 1).

    habits.py SHARED [--parts train] [--shuffles 5000]
"""

import argparse
import csv
from collections import defaultdict
from pathlib import Path

import numpy as np

import moves
from judge import frames
from phrases import MANNERS, SINGERS, load

MORE = {"attack": "ms", "release": "ms", "swell": "dB", "peak": "of the note"}
NAMES = {**moves.NAMES, **MORE}
ASKED = {"vibrato rate": "straight", "vibrato depth": "straight", "vibrato start": "straight", "swell": "messa", "peak": "messa"}


def of(notes, curves):
    """`moves.of`, and how notes begin, swell, and end."""
    out = moves.of(notes, curves)
    level = moves.mean(curves[:, 1], 3)
    notes = [(int(round(a)), min(int(round(b)), len(level))) for a, b, _ in notes]
    for name in MORE:
        out[name] = []
    on, off = notes[0]
    if off - on > 40:
        loud = np.median(level[on + 15 : off - 8])
        up = np.flatnonzero(level[: on + 40] > loud - 3)
        low = np.flatnonzero(level[: up[0]] < loud - 20) if len(up) else []
        if len(low):
            out["attack"].append(10.0 * (up[0] - low[-1]))
    on, off = notes[-1]
    if off - on > 40:
        loud = np.median(level[on + 15 : off - 8])
        last = np.flatnonzero(level > loud - 3)[-1]
        gone = np.flatnonzero(level[last:] < loud - 20)
        if len(gone):
            out["release"].append(10.0 * gone[0])
    for on, off in notes:
        if off - on >= moves.HELD:
            x = moves.mean(level[on + 15 : off - 10], 21)
            out["swell"].append(x[len(x) // 2 :].mean() - x[: len(x) // 2].mean())
            out["peak"].append(x.argmax() / len(x))
    return out


def by_take(phrases, curves=None):
    """[(singer, section and manner, group, {habit: middle})], a row a take."""
    takes = defaultdict(list)
    for p, x in zip(phrases, curves or [p.curves for p in phrases]):
        takes[p.id.split("#")[0]].append((p, of(p.notes, frames(x))))
    rows = []
    for breaths in takes.values():
        p = breaths[0][0]
        manner = MANNERS[int(p.score[0, -len(MANNERS) :].argmax())]
        habit = {}
        for name in NAMES:
            v = [x for _, one in breaths for x in one[name] if np.isfinite(x)]
            if v and ASKED.get(name) != manner:
                habit[name] = float(np.median(v))
        rows.append((p.singer, p.group.split("-")[1] + " " + manner, p.group, habit))
    return rows


def spreads(value, who, cell):
    """The singers' spread and the takes', the cells' means taken out."""
    x = value - np.array([value[cell == c].mean() for c in range(cell.max() + 1)])[cell]
    each = [x[who == w] for w in np.unique(who)]
    n, k = len(x), len(each)
    inside = sum(((v - v.mean()) ** 2).sum() for v in each) / (n - k)
    between = sum(len(v) * (v.mean() - x.mean()) ** 2 for v in each) / (k - 1)
    size = (n - sum(len(v) ** 2 for v in each) / n) / (k - 1)
    return np.sqrt(max((between - inside) / size, 0)), np.sqrt(inside), between / inside


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("shared")
    ask.add_argument("--shuffles", type=int, default=5000)
    ask = ask.parse_args()
    rows = by_take(load(ask.shared, {"train"}))
    dice = np.random.default_rng(1)
    for sex in "fm":
        own = [r for r in rows if SINGERS[r[0]][0] == sex]
        found = []
        for name in NAMES:
            have = [r for r in own if name in r[3]]
            who = np.array([r[0] for r in have])
            _, cell = np.unique([r[1] for r in have], return_inverse=True)
            value = np.array([r[3][name] for r in have])
            low, high = np.quantile(value, [0.01, 0.99])  # one misread take must not decide
            value = value.clip(low, high)
            a, b, f = spreads(value, who, cell)
            more = 0
            order = np.argsort(cell, kind="stable")
            edges = np.flatnonzero(np.diff(cell[order])) + 1
            for _ in range(ask.shuffles):
                mixed = who.copy()
                for part in np.split(order, edges):
                    mixed[part] = who[dice.permutation(part)]
                more += spreads(value, mixed, cell)[2] >= f
            # Half the takes by whole groups, to say how sure the ratio is.
            groups = np.array([r[2] for r in have])
            again = []
            for _ in range(500):
                pick = np.concatenate([np.concatenate([np.flatnonzero(groups == g) for g in dice.choice(np.unique(groups[who == w]), len(np.unique(groups[who == w])))]) for w in np.unique(who)])
                _, c = np.unique(cell[pick], return_inverse=True)
                aa, bb, _ = spreads(value[pick], who[pick], c)
                again.append(aa / bb)
            middles = {SINGERS[w]: float(np.median(value[who == w])) for w in np.unique(who)}
            found.append([name, a, b, a / b, *np.quantile(again, [0.05, 0.95]), (more + 1) / (ask.shuffles + 1), len(have), middles])
        rank = np.argsort([f[6] for f in found])
        worst = 0
        for place, k in enumerate(rank):
            worst = max(worst, min(found[k][6] * (len(found) - place), 1))
            found[k].append(worst)
        print(f"\n{sex}: {len(own)} takes\nhabit, unit, singers' spread, takes' spread, ratio (90 %), p after Holm, takes, personal, middles")
        for name, a, b, r, lo, hi, _, n, middles, p in sorted(found, key=lambda f: -f[3]):
            print(f"{name:18s} {NAMES[name]:12s} {a:7.2f} {b:7.2f} {r:5.2f} ({lo:.2f}..{hi:.2f}) {p:.4f} {n:5d} {'YES' if r >= 1 and p < 0.01 else 'no '} " + " ".join(f"{s}:{v:.3g}" for s, v in middles.items()))


if __name__ == "__main__":
    main()
