"""Made-up steps for the game's player to be held against: the leaps put back between them (`between.py`), and a pick that a silent note changes (`group.py`).

    LEAPS=1 pick_example.py OUT          OUT.json

`steps`: a row a step of 20 ms (key, dB, dB); `values`: the two rows, 10 ms apart, each becomes. In it a leap up and one down that begin early or end late in a step, two such steps in a row, a slow slide, and a vibrato that must stay as it is.
`notes` (on, off in hundredths of a second from the first step's beginning, key) and `draws`, each a phrase's steps, loudness being the departure from what is asked; for each draw `stray` (half-tones off over 0.2, summed),
`loudest` (dB, a note), `unheard` (12 for each note under -14); `was` and `is`: the draw picked without and with the last.
"""

import json
import sys
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1] / "curves")]
import between  # noqa: E402
import breath  # noqa: E402
import group  # noqa: E402

show = lambda x: [[float(f"{v:.7g}") for v in row] for row in np.asarray(x)]


def main(out):
    assert between.LEAPS
    breath.STRAY = group.FREE
    dice = np.random.default_rng(1)
    key = [60, 60.1, 60, 60.7, 63, 63.1, 63, 62.2, 58, 58, 59.5, 64, 70, 70.1, 70, 69.8, 69.6, 69.4, 69.2, 69, 69.3, 69.0, 68.7, 69.0, 69.3, 69, 69]
    steps = np.stack([key, dice.uniform(-6, 4, len(key)), dice.uniform(-4, 4, len(key))], 1)
    notes = np.array([[10, 34, 60], [34, 41, 65], [50, 74, 62]], float)
    now = notes[np.clip(np.searchsorted(notes[:, 0], np.arange(42) * 2 + 0.5, side="right") - 1, 0, 2), 2]
    # The first is the truest and leaves its short note out; the second is a little less true, and sounds; the third is far off.
    draws = [np.stack([now + lean, dice.uniform(-3, 3, 42), dice.uniform(-3, 3, 42)], 1) for lean in (0.05, 0.31, 0.9)]
    draws[0][17:21, 1] = [-12, -22, -30, -25]
    draws = np.array(show(np.concatenate(draws))).reshape(3, 42, 3)
    stray, unheard = [breath.stray(notes, x) for x in draws], [group.unheard(notes, x) for x in draws]
    data = {"steps": show(steps), "values": show(between.frames(steps)), "notes": notes.tolist(), "draws": [show(x) for x in draws], "stray": np.round(stray, 6).tolist(),
            "loudest": [np.round(group.loudest(notes, x), 6).tolist() for x in draws], "unheard": unheard, "was": int(np.argmin(stray)), "is": int(np.argmin(np.add(stray, unheard)))}
    assert data["was"] != data["is"]
    Path(f"{out}.json").write_text("{\n" + ",\n".join(f'"{k}": {json.dumps(v)}' for k, v in data.items()) + "\n}\n")
    print({k: data[k] for k in ("stray", "loudest", "unheard", "was", "is")}, [round(v, 2) for v in between.frames(steps)[:, 0]])


if __name__ == "__main__":
    main(sys.argv[1])
