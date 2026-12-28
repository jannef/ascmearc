"""Held notes of some takes one by one, the network at the player's own place against the recording: first and second partial and loudness, ours less the recording, the middle of a note's stretches of 0.3 s.

    one_by_one.py CHECKPOINT-rest.pt LESSONS.pt FROM TO TAKE ... [--draws 4] [--gain PLAYER]   LESSONS.pt.0 holds the takes; --gain: dB to add to a player's recording made into lessons by itself"""
import argparse
import collections
import sys
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent), *(str(Path(__file__).resolve().parent.parent / d) for d in ("clarinet", "instruments", "curves"))]
import calm  # noqa: E402  # isort: skip
import low_first as near  # noqa: E402
import torch  # noqa: E402
import voice as instrument  # noqa: E402

ask = argparse.ArgumentParser()
ask.add_argument("checkpoint")
ask.add_argument("lessons")
ask.add_argument("low", type=int)
ask.add_argument("high", type=int)
ask.add_argument("takes", nargs="+")
ask.add_argument("--draws", type=int, default=4)
ask.add_argument("--gain", type=float, default=0)
ask = ask.parse_args()
voice, names, _ = calm.load(ask.checkpoint)
loud = lambda y: 10 * np.log10(np.mean(y**2) + 1e-12)
every = []
for t in torch.load(ask.lessons + ".0", map_location="cpu"):
    if t["id"] not in ask.takes:
        continue
    t["level"] = t["level"] + ask.gain
    real = t["sound"].numpy().ravel().astype(float) / 32767 * 10 ** (ask.gain / 20)
    cut = lambda y, a: y[a * near.HOP : (a + near.W) * near.HOP]
    some = [s for s in near.stretches(t, ask.low, ask.high) if len(cut(real, s[0])) == near.W * near.HOP]
    ours = [instrument.play(voice, instrument.given(t, names), d).numpy().ravel().astype(float) for d in range(1, ask.draws + 1)]
    notes, last = [], None
    for s in some:  # a note: stretches of one key that follow each other
        if last is None or s[1] != last[1] or s[0] - last[0] > 2 * near.W:
            notes.append([])
        notes[-1].append(s)
        last = s
    for note in notes:
        d = np.median([[*(near.first(cut(y, a), f0) - near.first(cut(real, a), f0)), loud(cut(y, a)) - loud(cut(real, a))] for a, _, _, f0 in note for y in ours if len(cut(y, a)) == near.W * near.HOP], 0)
        every.append((t["singer"], t["id"], note[0][1], *d))
        print(f"{t['id']:8} {note[0][1]:3} at {note[0][0] / 200:5.1f} s, {len(note):2} stretches, asked {np.mean([s[2] for s in note]):5.1f} dB: first {d[0]:+5.1f}, second {d[1]:+5.1f}, loudness {d[2]:+5.1f}")
by = collections.defaultdict(list)
for s, _, k, first, *_ in every:
    by[s, k].append(first)
print(f"mean miss of the first partial, each player and key once: {np.mean([abs(np.median(v)) for v in by.values()]):.2f} dB of {len(by)}; loudness over 2 dB off: {sum(abs(e[5]) > 2 for e in every)} of {len(every)}")
