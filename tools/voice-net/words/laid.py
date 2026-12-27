"""Writes what this layout makes of the phrases of the game's test (`crates/ascmearc-music/src/laid.toml`), for the port to be held to:

    laid.py LAID.toml        rewrites `told`, `held`, and `vowels` of every phrase

The file's own head says what they are. Run it after a change of `signs.lay` or `words.notes_of` that the game is to follow.
"""

import re
import sys
import tomllib
from pathlib import Path

import numpy as np

import signs
import words

START = 0.3  # seconds at which `signs.read` begins

path = Path(sys.argv[1])
text = path.read_text()
head = text[: text.index("[[phrase]]")]
table = signs.Table(path)
beside = tomllib.loads(text)["beside"]
number = lambda x: f"{round(float(x), 4):g}".replace("-0", "0") if abs(x) < 5e-5 else f"{round(float(x), 4):g}"
rows = lambda name, them: f"{name} = [\n" + "".join(f"  [{', '.join(row)}],\n" for row in them) + "]\n"
out = []
for phrase in tomllib.loads(text)["phrase"]:
    score = re.sub(r":([\d.]+)\^", lambda m: f":{2 * float(m[1])}", phrase["notes"])
    told, held, vowels, seconds = [], [], [], START
    for token in score.split():
        seconds += float(re.match(r"[^:]+:([\d.]+)", token)[1])
    grid = np.arange(START, seconds, 0.1)
    shown = np.zeros((len(grid), 5))
    breaths = signs.lay(signs.read("tempo 60 " + score), table)
    for laid in breaths:
        told += [[on - START, off - START, key] for on, off, key in words.notes_of(laid)]
        for h in laid.held:
            noise = h.row["noise"][2] - beside if "noise" in h.row else 0
            sag = signs.SAGS.get(h.ipa, 0) * min(h.pace, 1)
            held.append([h.ipa, h.at - START, h.to - START, h.pace, h.row.get("burst", 0), noise, h.leak, sag])
        begin = min([laid.notes[0][0]] + [h.at for h in laid.held])
        inside = (grid >= begin) & (grid <= laid.end + 0.07)
        shown[inside] = words.shares(laid, grid[inside])
    out.append(
        f'[[phrase]]\nwhat = "{phrase["what"]}"\nnotes = "{phrase["notes"]}"\n'
        + rows("told", [[number(x) for x in row] for row in told])
        + rows("held", [[f'"{row[0]}"', "[" + ", ".join(number(x) for x in row[1:]) + "]"] for row in held])
        + "vowels = [\n" + "".join("  " + " ".join(f"[{', '.join(number(x) for x in row)}]," for row in shown[k : k + 5]) + "\n" for k in range(0, len(shown), 5)) + "]\n"
    )
path.write_text(head + "\n".join(out))
