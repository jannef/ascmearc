"""Whether quick notes inside a breath are sung as loud as others, beside the real takes: decides nothing.

    quick.py OLD_RUN OLD_SHARED SHARED WORDS RUN... [--part val]

A note's loudness is `marks.measured`'s, over its breath's middle one; sung less real, dB, by length and pitch, four draws; the first note apart. Then the
quick notes that begin a breath, up to its first of 0.6 s and more, over that long one: real, and sung.
"""

import argparse

import numpy as np
import torch

from judge import open_net, perform
from marks import measured
from phrases import SINGERS, load
from singers import load as lessons

LENGTHS = ((8, 15), (15, 30), (30, 60), (60, 10**6))  # hundredths of a second


def over(p, x):
    loud = measured(p.notes, x[:, 1])[0]
    return loud - np.median(loud)


def show(name, net, some):
    rows, begins = [], []
    for k in range(4):
        for p, x in zip(some, perform(net, some, 1000 * k + 5, 1.0, "cuda")):
            laid = getattr(p, "laid", 0)
            off = over(p, x + laid) - over(p, p.curves + laid)
            long = np.flatnonzero(p.notes[:, 1] - p.notes[:, 0] >= 60)
            if len(long) and long[0]:
                real, sung = (measured(p.notes, y[:, 1])[0] for y in (p.curves + laid, x + laid))
                begins += [(SINGERS[p.singer][0], real[i] - real[long[0]], sung[i] - sung[long[0]], p.notes[i, 2] - p.notes[long[0], 2], i) for i in range(long[0])]
            inside = np.arange(len(p.notes)) > 0
            rows += [(SINGERS[p.singer][0], key, off_ - on, d) for (on, off_, key), d, i in zip(p.notes, off, inside) if i]
    for who, low, high, what in (("m", 0, 51, "men to E flat 3"), ("m", 52, 127, "men above"), ("f", 0, 127, "women")):
        text = []
        for a, b in LENGTHS:
            d = np.array([r[3] for r in rows if r[0] == who and low <= r[1] <= high and a <= r[2] < b])
            text.append(f"{a / 100:.2f} s on: " + (f"{np.median(d):+.1f} ({np.quantile(d, 0.1):+.1f}..{np.quantile(d, 0.9):+.1f}), {len(d) // 4} notes" if len(d) >= 20 else "too few"))
        print(f"{name}, {what}: " + " | ".join(text), flush=True)
    for who in "mf":
        for what, ok in (("the first", lambda b: b[4] == 0), ("the others", lambda b: b[4] > 0), ("3 semitones and more under it", lambda b: b[3] <= -3)):
            b = np.array([b[1:3] for b in begins if b[0] == who and ok(b)])
            if len(b) >= 20:
                print(f"{name}, {who}, quick notes that begin a breath, {what}: real {np.median(b[:, 0]):+.1f}, sung {np.median(b[:, 1]):+.1f}; a tenth under {np.quantile(b[:, 0], 0.1):+.1f} and {np.quantile(b[:, 1], 0.1):+.1f} ({len(b) // 4})", flush=True)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--part", default="val")
    for name in ("old", "old_shared", "shared", "words"):
        ask.add_argument(name)
    ask.add_argument("runs", nargs="*")
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(0.12)
    many = lambda some: [p for p in some if len(p.notes) >= 4]
    before, some = many(load(ask.old_shared, {ask.part})), many(lessons(ask.shared, {ask.part}, ask.words))
    show("today", open_net(ask.old, before[0].score.shape[1], "cuda"), before)
    for run in ask.runs:
        show(run, open_net(run, some[0].score.shape[1], "cuda"), some)


if __name__ == "__main__":
    main()
