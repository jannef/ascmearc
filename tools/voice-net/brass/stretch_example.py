"""Made-up draws for the game's player to be held against: where a breath is cut into stretches of eight notes (`stretch.cuts`), and which of four draws is picked at the end of each (`group.true`).

    stretch_example.py OUT          OUT.json

`notes`: on, off in hundredths of a second from the first step's beginning, key; nineteen, so three stretches. `steps`: how many steps of 20 ms the breath has. `cuts`: the step at which each stretch begins, and the end:
the first step whose middle does not lie before the ninth note's beginning, and the seventeenth's. `draws`: four, each a row a step (key; dB from what is asked; dB). For each stretch, and each draw, looked at up to the stretch's end
and by that stretch's notes alone: `wrong`, how many notes of 0.12 s and longer lie over a half-tone off or hardly sound (their loudest step past the first fifth more than 14 dB under what is asked); `sum`, the half-tones off over 0.2,
summed, and 12 for every note that hardly sounds, short ones too. `picked`: the draw with the fewest wrong, among equals with the least sum; `by_sum`: which the sum alone would have picked.

After a pick all four go on from the one that was picked: its last three steps and its memory are everybody's, each keeps its own chance. A breath of up to eight notes has one stretch and comes out as if it were picked once, bit for bit.
The draws here are whole breaths and do not go on from each other; they are for the cuts, the counting, and the choice.
"""

import json
import sys
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1] / "curves")]
import breath  # noqa: E402
import group  # noqa: E402
import stretch  # noqa: E402


def main(out):
    breath.STRAY = group.FREE
    dice = np.random.default_rng(1)
    # Odd hundredths too, and short notes: the first stretch ends in one of 0.11 s, a repeated note begins the third.
    long = [24, 25, 13, 12, 11, 30, 41, 11, 19, 24, 11, 36, 25, 12, 24, 23, 24, 11, 50]
    ends = np.cumsum(long) + 10
    key = [60, 62, 64, 65, 67, 65, 64, 72, 71, 69, 67, 60, 62, 64, 65, 67, 67, 69, 60]
    notes = np.array([[b - n, b, k] for b, n, k in zip(ends, long, key)], float)
    steps = int(notes[-1, 1] + 16) // 2
    middle = np.arange(steps) * 2 + 0.5
    now = notes[np.clip(np.searchsorted(notes[:, 0], middle, side="right") - 1, 0, None), 2]
    # Half-tones off, a note and draw: the first draw is the truest by the sum in both first stretches, but for one longer note.
    off = np.full((4, 19), 0.1)
    off[0, 2], off[1, :6], off[2, 5], off[3, 1] = 1.3, 0.45, 1.6, -2.0
    off[0, 9], off[1, 10], off[2, 8:16], off[3, 12:15] = 1.2, 3.0, 0.7, -1.1
    off[0, 16:], off[1, 18], off[2, 17] = 0.3, 1.2, 1.5
    silent = [(3, 6), (1, 13), (3, 18), (2, 7)]
    draws = []
    for d in range(4):
        at = np.clip(np.searchsorted(notes[:, 0], middle, side="right") - 1, 0, None)
        x = np.stack([now + off[d][at] + dice.normal(0, 0.03, steps), dice.uniform(-3, 3, steps), dice.uniform(-3, 3, steps)], 1)
        for who, n in silent:
            if who == d:
                x[(middle >= notes[n, 0] - 1) & (middle <= notes[n, 1] + 1), 1] = -22
        draws.append([[float(f"{v:.7g}") for v in row] for row in x])
    x = np.array(draws)
    cuts = stretch.cuts(notes, steps, stretch.EVERY)
    data = {"notes": notes.tolist(), "steps": steps, "cuts": cuts, "wrong": [], "sum": [], "picked": [], "by_sum": []}
    for k, end in enumerate(cuts[1:]):
        here = notes[k * stretch.EVERY : (k + 1) * stretch.EVERY]
        true = [group.true(here, x[d, :end]) for d in range(4)]
        data["wrong"].append([w for w, _ in true])
        data["sum"].append([round(s, 6) for _, s in true])
        data["picked"].append(min(range(4), key=lambda d: true[d]))
        data["by_sum"].append(min(range(4), key=lambda d: true[d][1]))
    assert data["picked"] != data["by_sum"]
    data["draws"] = draws
    Path(f"{out}.json").write_text("{\n" + ",\n".join(f'"{k}": {json.dumps(v)}' for k, v in data.items()) + "\n}\n")
    print({k: data[k] for k in ("cuts", "wrong", "sum", "picked", "by_sum")})


if __name__ == "__main__":
    main(sys.argv[1])
