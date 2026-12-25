"""The notes a take sings, found from its pitch: its score, as a player would have read it.

    align.py SPLIT SHARED      SHARED/curves/*.npz -> SHARED/scores/*.json, SHARED/aligned.csv

A scale or an arpeggio is kept when its notes are those of a scale or an arpeggio; a long tone when it
is one note; a song when most other singers' takes of it have nearly the same tune.
"""

import csv
import json
import sys
from pathlib import Path

import numpy as np

SWITCH = 3.0  # what a change of note costs: so many frames a semitone off
SPOKEN = {"a": "ah", "e": "eh", "i": "ee", "o": "oh", "u": "ooh", "song": "song"}


def fill(key):
    """The pitch with its gaps drawn straight over."""
    ok = ~np.isnan(key)
    return np.interp(np.arange(len(key)), np.flatnonzero(ok), key[ok])


def smooth(x, n):
    pad = np.pad(x, n // 2, mode="edge")
    return np.convolve(pad, np.ones(n) / n, "valid")[: len(x)]


def spans(flags):
    edge = np.flatnonzero(np.diff(np.concatenate([[0], flags.astype(int), [0]])))
    return list(zip(edge[::2], edge[1::2]))


def tuning(key, loud):
    """Semitones over A440 the take lies, -0.5 to 0.5: the circular mean where the pitch stands."""
    flat = smooth(fill(key), 17)
    still = loud & (np.abs(np.gradient(flat)) < 0.02)
    if still.sum() < 20:
        return None
    turn = np.exp(2j * np.pi * flat[still]).mean()
    return float(np.angle(turn) / (2 * np.pi))


def notes_of(key, level):
    """[on, off, key] in frames, and the tuning."""
    voiced = ~np.isnan(key)
    if voiced.sum() < 30:
        return None, None
    top = np.percentile(level[voiced], 80)
    loud = voiced & (level > top - 25)
    # A stop or a consonant shorter than this does not end a breath.
    for a, b in spans(~loud):
        if b - a < 12 and a > 0 and b < len(loud):
            loud[a:b] = True
    for a, b in spans(loud):
        if b - a < 8:
            loud[a:b] = False
    off = tuning(key, loud & voiced)
    if off is None:
        return None, None
    out = []
    for a, b in spans(loud):
        if (voiced[a:b]).sum() < 6:
            continue
        x = fill(key)[a:b] - off
        states = np.arange(int(np.floor(x.min())), int(np.ceil(x.max())) + 1)
        cost = np.minimum(np.abs(x[:, None] - states[None]), 1.5) ** 2
        total, back = cost[0].copy(), np.zeros(cost.shape, int)
        for t in range(1, len(x)):
            best = total.argmin()
            change = total[best] + SWITCH < total
            back[t] = np.where(change, best, np.arange(len(states)))
            total = np.where(change, total[best] + SWITCH, total) + cost[t]
        path = np.zeros(len(x), int)
        path[-1] = total.argmin()
        for t in range(len(x) - 1, 0, -1):
            path[t - 1] = back[t, path[t]]
        cuts = [0, *(np.flatnonzero(np.diff(path)) + 1), len(x)]
        phrase = [[a + p, a + q, int(states[path[p]])] for p, q in zip(cuts, cuts[1:])]
        # A scoop or a fall away is no note.
        for end in (0, -1):
            while len(phrase) > 1 and phrase[end][1] - phrase[end][0] < 9:
                gone = phrase.pop(end)
                phrase[end][0 if end == 0 else 1] = gone[0 if end == 0 else 1]
        # Nor is what a slide passes through.
        k = 1
        while k < len(phrase) - 1:
            p, m, n = phrase[k - 1 : k + 2]
            if m[1] - m[0] < 7 and min(p[2], n[2]) <= m[2] <= max(p[2], n[2]):
                half = (p[2] + n[2]) / 2
                inside = x[m[0] - a : m[1] - a]
                past = np.flatnonzero((inside - half) * np.sign(n[2] - p[2] or 1) > 0)
                at = m[0] + (int(past[0]) if len(past) else len(inside))
                p[1] = n[0] = at
                phrase.pop(k)
                if p[2] == n[2]:
                    p[1] = n[1]
                    phrase.pop(k)
            else:
                k += 1
        # One key sung twice: the level dips between.
        done = []
        for on, end, k in phrase:
            at = on
            piece = smooth(level[on:end], 3)
            for t in range(12, len(piece) - 12):
                sides = min(np.median(piece[max(0, t - 25) : t - 4]), np.median(piece[t + 5 : t + 30]))
                if piece[t] == piece[t - 10 : t + 11].min() and piece[t] < sides - 8 and on + t - at > 12:
                    done.append([at, on + t, k])
                    at = on + t
            done.append([at, end, k])
        out.append(done)
    return out, off


def reason(section, steps, keys):
    """Why a take is not what its name says; empty when it is."""
    if section == "long":
        return "" if len(keys) == 1 else f"{len(keys)} notes"
    if len(keys) < 5:
        return f"{len(keys)} notes"
    steps = [s for s in steps if s != 0]
    allowed = {1, 2} if section == "scales" else {3, 4, 5}
    odd = [s for s in steps if abs(s) not in allowed]
    if len(odd) > (1 if len(steps) > 7 else 0):
        return f"steps {odd}"
    if section == "scales":
        chroma = {(k - keys[0]) % 12 for k in keys}
        if len(chroma) > 8:
            return f"{len(chroma)} pitch classes"
    return ""


def distance(a, b):
    """Edits between two tunes, over the longer's length; each tune as steps, repeats left out."""
    a, b = [s for s in a if s], [s for s in b if s]
    row = np.arange(len(b) + 1)
    for i, x in enumerate(a, 1):
        last, row = row, np.empty_like(row)
        row[0] = i
        for j, y in enumerate(b, 1):
            row[j] = min(last[j] + 1, row[j - 1] + 1, last[j - 1] + (x != y))
    return row[-1] / max(len(a), len(b), 1)


def main(split, shared):
    takes = [r for r in csv.DictReader(open(split)) if r["part"] in ("train", "val", "test")]
    found = {}
    for row in takes:
        stem = row["id"]
        data = np.load(shared / "curves" / f"{stem}.npz")
        phrases, off = notes_of(data["key"].astype(float), data["level"].astype(float))
        notes = [n for p in phrases or [] for n in p]
        found[stem] = (row, phrases, off, [b[2] - a[2] for a, b in zip(notes, notes[1:])])
    songs = {}
    for stem, (row, _, _, steps) in found.items():
        if row["section"] == "excerpt":
            songs.setdefault(row["key"], []).append((stem, steps))
    (shared / "scores").mkdir(exist_ok=True)
    table = csv.writer(open(shared / "aligned.csv", "w", newline=""), lineterminator="\n")
    table.writerow(["stem", "singer", "section", "manner", "part", "aligned", "why", "notes", "seconds"])
    for stem, (row, phrases, off, steps) in found.items():
        notes = [n for p in phrases or [] for n in p]
        why = "no pitch" if not notes else ""
        if not why and row["section"] == "excerpt":
            others = [distance(steps, s) for other, s in songs[row["key"]] if other != stem]
            near = float(np.median(others))
            why = f"{near:.2f} from the others' tune" if near > 0.45 else ""
        elif not why:
            why = reason(row["section"], steps, [n[2] for n in notes])
        seconds = sum(n[1] - n[0] for n in notes) / 100
        table.writerow([stem, row["singer"], row["section"], row["manner"], row["part"], int(not why), why, len(notes), f"{seconds:.2f}"])
        path = shared / "scores" / f"{stem}.json"
        path.unlink(missing_ok=True)
        if why:
            continue
        score = {
            "id": stem, "singer": row["singer"], "manner": row["manner"], "vowel": SPOKEN[row["vowel"]],
            "end": notes[-1][1] / 100, "tuning": round(off, 3),
            "notes": [[a / 100, b / 100, k] for a, b, k in notes], "says": [], "loud": [],
        }
        path.write_text(json.dumps(score) + "\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
