"""What is measured together: a sound file, or a render's KEY, whose breaths are gathered by singer.

A line of a KEY is `SEED AT NAME | sign from to strong | ...`, or `... | C from to sign last | V from to leaves comes | N length ...`, times from the breath's own 0; beside it, in the folder of the KEY's name
without .key, SEED.f32 (raw 32-bit floats at 44.1 kHz) and SEED.first, the time of its first sample. AT modulo 1000 is the breath's
place in the piece."""
import json
import pathlib

import numpy as np

from sound import prepared, read


def signs(fields):
    """[(sign, from, to)] of a KEY's line, in either form. In the second a V is the way from one vowel to the next, so that a vowel stands
    from the end of one V to the next V or consonant."""
    rows = [f.split() for f in fields]
    if not any(r[0] == "N" for r in rows):
        return [(s, float(a), float(b)) for s, a, b, *_ in rows]
    out = [(r[3], float(r[1]), float(r[2])) for r in rows if r[0] == "C"]
    ways = [(float(r[1]), float(r[2]), r[4]) for r in rows if r[0] == "V"]
    end = next(float(r[1]) for r in rows if r[0] == "N")
    consonants = [a for _, a, _ in out]
    for k, (_, begin, name) in enumerate(ways):
        out.append((name, begin, min([a for a in consonants if a >= begin] + [w[0] for w in ways[k + 1 : k + 2]] + [end])))
    return sorted((o for o in out if o[2] > o[1]), key=lambda o: o[1])


def voices(path, begin=0.0, end=None):
    """{name: [(Sound, its beginning in s, marks or None)]}, and how many had nothing to measure."""
    path = pathlib.Path(path)
    if path.suffix != ".key":
        marks = path.with_suffix(".marks.json")
        marks = [(s, a - begin, b - begin) for s, a, b in json.loads(marks.read_text())] if marks.exists() else None
        sound = read(path, begin, end)
        return ({"": [(sound, begin, marks)]} if sound else {}), int(sound is None)
    out, empty, had = {}, 0, set()
    for line in path.read_text().splitlines():
        head, *fields = line.split(" | ")
        seed, at, name = head.split()
        if seed in had:  # the program performs a piece twice, so a KEY has each line twice, and a file its breath twice, end to end
            continue
        had.add(seed)
        file = path.with_suffix("") / f"{seed}.f32"
        first = float(file.with_suffix(".first").read_text())
        x = np.fromfile(file, "<f4")
        half = len(x) // 2
        x = x[:half] if len(x) % 2 == 0 and np.array_equal(x[:half], x[half:]) else x
        sound = prepared(x, 44100) if len(x) else None
        if sound is None:
            empty += 1
            continue
        marks = [(s, a - first, b - first) for s, a, b in signs(fields)]
        out.setdefault(name, []).append((sound, float(at) % 1000 + first, marks or None))
    return out, empty
