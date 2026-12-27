"""What our scores ask of the strings: how long, how joined, how high, bowed or plucked.

    asked.py DUMPS MUSIC      DUMPS/PIECE.txt of `cargo xtask music PIECE --dump`, MUSIC the folder `assets/music`; nothing but Python needed

A note is *slurred* if it sounds until the next of its voice begins, or the one before did so with it. *Tremolo*: four or more of one pitch (or one chord) at under 0.13 s from
one to the next. *Shake*: two pitches to and fro as fast. Shares are of strokes, and of the time in which a voice plays that way.
"""

import re
import sys
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

STRINGS = {"violins": "violins", "violas": "violas", "cellos": "cellos", "basses": "basses", "pizzicato": "plucked"}
WAYS = ["plucked", "tremolo", "shake", "separate, under 0.13 s", "separate, 0.13 to 0.3 s", "separate, longer", "slurred, under 0.13 s", "slurred, 0.13 to 0.3 s", "slurred, longer"]
FAST, QUICK = 0.13, 0.3


def patches(text):
    return {m[1]: m[2] for m in re.finditer(r'\[\[play\.voice\]\]\s*(?:#.*\n)*id = "([^"]+)"\s*(?:#.*\n)*patch = "([^"]+)"', text)}


def read(path):
    """{voice: [(on, off, keys)]}, seconds; chords as one stroke."""
    tempo, names, notes = [], {}, defaultdict(lambda: defaultdict(list))
    for line in open(path):
        w = line.split()
        if not w:
            continue
        if w[0] == "tempo":
            tempo.append((float(Fraction(w[1])), float(Fraction(w[3]))))
        elif w[0] == "channel":
            names["ch" + w[1]] = w[2]
        elif w[0] == "note":
            notes[w[4]][Fraction(w[2])].append((Fraction(w[2]) + Fraction(w[3][1:]), float(w[6])))
    ends = [t for t, _ in tempo[1:]] + [1e9]

    def seconds(at):
        return sum(max(min(float(at), b) - a, 0) * p for (a, p), b in zip(tempo, ends))

    return {names[c]: [(seconds(on), seconds(max(e for e, _ in found)), tuple(sorted(k for _, k in found)), max(e for e, _ in found) == after)
                       for (on, found), after in zip(sorted(by.items()), [on for on in sorted(by)][1:] + [None])] for c, by in notes.items()}


def ways(strokes):
    """The way each stroke is played."""
    n = len(strokes)
    far = [strokes[i + 1][0] - strokes[i][0] if i + 1 < n else 9 for i in range(n)]
    out = [None] * n
    i = 0
    while i < n:
        for back, name in ((1, "tremolo"), (2, "shake")):
            j = i
            while j + 1 < n and far[j] < FAST and (j + 1 - i < back or strokes[j + 1][2] == strokes[j + 1 - back][2]):
                j += 1
            if j - i >= 3 and (back == 1 or strokes[i][2] != strokes[i + 1][2]):
                out[i : j + 1] = [name] * (j + 1 - i)
                break
        i = j + 1 if out[i] else i + 1
    for i in range(n):
        if out[i] is None:
            on, off, _, joined = strokes[i]
            slurred = joined or (i > 0 and strokes[i - 1][3])
            long = min(far[i], max(off - on, 0) * 25 / 23) if not joined else far[i]
            out[i] = ("slurred, " if slurred else "separate, ") + ("under 0.13 s" if long < FAST else "0.13 to 0.3 s" if long < QUICK else "longer")
    return out


def main():
    count, time, keys, chords, pieces = (defaultdict(lambda: defaultdict(float)) for _ in range(5))
    for path in sorted(Path(sys.argv[1]).glob("*.txt")):
        if path.stem == "fixture":
            continue
        plays = patches((Path(sys.argv[2]) / f"{path.stem}.toml").read_text())
        for voice, strokes in read(path).items():
            who = STRINGS.get(plays.get(voice))
            if not who:
                continue
            for (on, off, ks, _), way in zip(strokes, ways(strokes) if who != "plucked" else ["plucked"] * len(strokes)):
                if who == "plucked":
                    name = {"V": "violins", "B": "violas", "C": "cellos", "K": "basses"}["K" if voice.startswith("CB") else "C" if voice.startswith("Vc") else voice[0]]
                else:
                    name = who
                count[name][way] += 1
                time[name][way] += off - on
                pieces[path.stem][way] += off - on
                chords[name][len(ks) if way != "plucked" else 0] += 1
                for k in ks:
                    keys[name][k] += off - on
    print(f"{'share of strokes / of time, %':32}" + "".join(f"{n:>14}" for n in count))
    for way in WAYS:
        print(f"{way:32}" + "".join(f"{100 * count[n][way] / sum(count[n].values()):7.1f}{100 * time[n][way] / sum(time[n].values()):7.1f}" for n in count))
    print(f"{'strokes, minutes':32}" + "".join(f"{sum(count[n].values()):8.0f}{sum(time[n].values()) / 60:6.0f}" for n in count))
    print(f"{'two and more keys at once, %':32}" + "".join(f"{100 * sum(v for k, v in chords[n].items() if k > 1) / sum(chords[n].values()):14.1f}" for n in count))
    for n in count:
        whole, run, marks = sum(keys[n].values()), 0, []
        for k in sorted(keys[n]):
            run += keys[n][k]
            for q in (0.01, 0.5, 0.99):
                if run >= q * whole and len(marks) < 1 + (0.01, 0.5, 0.99).index(q):
                    marks.append(k)
        print(f"{n}: keys {min(keys[n]):.0f} to {max(keys[n]):.0f}; hundredth, middle, 99 hundredths of the time {marks}")
    print(f"\n{'share of the strings time, %':32}" + "".join(f"{w[:12]:>14}" for w in ["minutes", *WAYS]))
    for p, by in pieces.items():
        whole = sum(by.values())
        print(f"{p:32}{whole / 60:14.1f}" + "".join(f"{100 * by[w] / whole:14.0f}" for w in WAYS))


if __name__ == "__main__":
    main()
