"""Breaks in a player's curves, a minute of notes, by height: the performer's against the recordings'.

    breaks.py SHARED NAME=FOLDER... -- ID...      FOLDER/ID.curves.npz of perform.py

  past    the pitch over 0.7 semitones outside the notes about it (each note and its neighbours in the breath)
  hole    loudness that falls by 9 dB or more within 80 ms and is back within 80 ms more
  dull    brightness 9 dB or more under its middle over the breath for 50 ms or more, in a note that sounds
  leap    brightness that moves by 9 dB or more within 50 ms
"""

import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import teach  # noqa: E402, F401
import phrases  # noqa: E402

KINDS = ["past", "hole", "dull", "leap"]


def events(on):
    return np.flatnonzero(np.diff(np.concatenate([[0], on.astype(int)])) == 1)


def of(x, notes):
    """[(frame, kind)] in a take's curves, `notes` in hundredths."""
    out = []
    for breath in phrases.breaths(notes):
        a, b = int(breath[0, 0]), int(breath[-1, 1])
        y = x[a:b]
        if b - a < 60:
            continue
        t = np.arange(a, b)
        n = np.clip(np.searchsorted(breath[:, 0], t, side="right") - 1, 0, len(breath) - 1)
        key = breath[:, 2]
        near = np.stack([key[np.clip(n + k, 0, len(key) - 1)] for k in (-1, 0, 1)])
        past = np.maximum(y[:, 0] - near.max(0), near.min(0) - y[:, 0])
        out += [(a + k, 0) for k in events(past > 0.7)]
        level, bright = y[:, 1], y[:, 2]
        most = np.lib.stride_tricks.sliding_window_view(np.pad(level, (8, 8), mode="edge"), 9)
        hole = np.minimum(most[: len(level)].max(1), most[8 : 8 + len(level)].max(1)) - level
        out += [(a + k, 1) for k in events(hole > 9)]
        dull = (np.median(bright) - bright > 9) & (level > -20)
        ends = np.flatnonzero(np.diff(np.concatenate([[0], dull.astype(int), [0]])))
        out += [(a + p, 2) for p, q in zip(ends[::2], ends[1::2]) if q - p >= 5]
        out += [(a + k, 3) for k in events((np.abs(bright[5:] - bright[:-5]) > 9) & (level[5:] > -20) & (level[:-5] > -20))]
    return out


def main():
    cut = sys.argv.index("--")
    shared = Path(sys.argv[1])
    sides = [("real", None), *(w.split("=") for w in sys.argv[2:cut])]
    zones = [(0, 64), (64, 70), (70, 76), (76, 200)]
    print(f"{'':12}" + "".join(f"  keys {a}-{b}: " + " ".join(f"{k:>5}" for k in KINDS) for a, b in zones))
    for name, folder in sides:
        hits, seconds = np.zeros((len(zones), 4)), np.zeros(len(zones))
        for take in sys.argv[cut + 1 :]:
            score = json.loads((shared / "scores" / f"{take}.json").read_text())
            notes = np.array(score["notes"]) * [100, 100, 1]
            data = np.load(shared / "curves" / f"{take}.npz")
            if folder is None:
                sung = np.zeros(len(data["key"]), bool)
                for on, off, _ in notes:
                    sung[int(on) : int(off)] = True
                x = phrases.tidy(data, score["tuning"], sung, notes)
            else:
                x = np.load(Path(folder) / f"{take}.curves.npz")["x"] - [score["tuning"], 0, 0]
            zone = lambda k: next(j for j, (a, b) in enumerate(zones) if a <= k < b)
            for on, off, k in notes:
                seconds[zone(k)] += (off - on) / 100
            for at, kind in of(x, notes):
                k = notes[np.clip(np.searchsorted(notes[:, 0], at, side="right") - 1, 0, None), 2]
                hits[zone(k), kind] += 1
        print(f"{name:12}" + "".join(f"  {s:8.0f} s:  " + " ".join(f"{v:5.1f}" for v in 60 * h / max(s, 1e-9)) for h, s in zip(hits, seconds)))


if __name__ == "__main__":
    main()
