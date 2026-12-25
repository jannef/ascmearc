"""The performer for any singer: a score in, curves out, both as ../FORMAT.md has them.

    sing.py RUN SCORE.json OUT.npz [--who f1+f4+f7] [--manner M] [--seed 1]

`level` is in dB from the note as written, -60 where nothing is sung; `key` holds the score's tuning.
"""

import argparse
import json
from pathlib import Path

import numpy as np
import torch

from judge import frames, open_net, perform
from phrases import LEAD, SINGERS, STEP, TAIL, Phrase, breaths, knows

SOPRANOS = "f1+f2+f3+f4+f6+f7+f9"
SILENT = -60.0


def blend(net, who):
    """The middle of some singers: nobody's own."""
    return net.who(torch.tensor([SINGERS.index(s) for s in who.split("+")])).mean(0, keepdim=True).detach()


def main():
    ask = argparse.ArgumentParser()
    for name in ("run", "score", "out"):
        ask.add_argument(name)
    ask.add_argument("--who", default=SOPRANOS)
    ask.add_argument("--manner")
    ask.add_argument("--seed", type=int, default=1)
    ask = ask.parse_args()
    score = json.loads(Path(ask.score).read_text())
    notes = np.array(score["notes"]) * [100, 100, 1]
    phrases, starts = [], []
    for breath in breaths(notes):
        first = int(breath[0, 0]) - LEAD
        breath = breath - [first, first, 0]
        length = (int(breath[-1, 1]) + TAIL) // STEP * STEP
        knows_, now = knows(breath, length, score["vowel"], ask.manner or score["manner"])
        phrases.append(Phrase(score["id"], "", "", 0, breath, knows_, now, None))
        starts.append(first)
    net = open_net(ask.run, phrases[0].score.shape[1], "cpu")
    count = int(100 * score["end"]) + TAIL
    key = np.full(count, np.nan)
    level, bright = np.full(count, SILENT), np.zeros(count)
    for p, first, x in zip(phrases, starts, perform(net, phrases, ask.seed, 1.0, "cpu", blend(net, ask.who))):
        x = frames(x)
        at = np.arange(first, first + len(x))
        # Two breaths may touch: the louder is heard.
        use = (at >= 0) & (at < count) & (x[:, 1] > np.append(level, SILENT)[np.clip(at, 0, count)])
        key[at[use]], level[at[use]], bright[at[use]] = x[use].T
    key += score.get("tuning", 0.0)
    level[level <= -29] = SILENT
    voiced = level > SILENT
    key[~voiced] = np.nan
    np.savez_compressed(ask.out, **{k: v.astype(np.float32) for k, v in {"key": key, "level": level, "bright": bright, "voiced": voiced, "harm": voiced}.items()})


if __name__ == "__main__":
    main()
