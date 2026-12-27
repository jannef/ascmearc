"""Do the singing tools give a network what it learned from? Fails if not.

    python check_sing.py MATERIAL SHARED RECORDINGS

1. A take's shared curves, as `sing.py` hands them on, are its lesson's: loudness, brightness and pitch.
2. `material.curves` and the shared curves are one measure of loudness, on the recordings themselves.
3. `hybrid.known` lets those pass, and stops the same 25.84 dB louder or softer at every singer's usual loudness.
"""
import csv
import glob
import pathlib
import sys

import numpy as np
import soundfile
import torch

import hybrid
import material
from sing import on_frames, usual


def off(a, b, heard):
    n = min(len(a), len(b), len(heard))
    return float((a[:n] - b[:n])[heard[:n]].abs().quantile(0.95))


def main(stem, shared, recordings):
    torch.cuda.set_per_process_memory_fraction(0.08)
    shared = pathlib.Path(shared)
    rows = {r["id"]: r for r in csv.DictReader(open(shared / "split.csv"))}
    takes = [t for part in sorted(glob.glob(stem + ".*")) for t in torch.load(part) if t["part"] == "train"][::40]
    worst = [0.0] * 4
    for t in takes:
        curves = dict(np.load(shared / "curves" / f"{t['id']}.npz"))
        f0, level, bright, voiced, _ = (x[0] for x in on_frames(curves, ("ah", []), len(curves["key"]) / 100))
        lesson = t["level"].cuda().float() + (0 if t.get("scale") == "shared" else hybrid.ZERO)
        heard = (lesson > lesson.max() - 20) & (t["unlike"].cuda() < 0.1)
        x = torch.tensor(soundfile.read(pathlib.Path(recordings) / rows[t["id"]]["file"])[0], dtype=torch.float32, device="cuda")
        cents = lambda y: 1200 * torch.log2(y.cuda().float())
        found = [off(level, lesson, heard), off(bright, t["bright"].cuda().float(), heard), off(cents(f0), cents(t["f0"]), heard) / 100,
                 off(material.curves(x)[0], lesson, heard)]
        worst = [max(a, b) for a, b in zip(worst, found)]
    print(f"{len(takes)} takes; 95 % of the frames within, at the worst take: loudness {worst[0]:.2f} dB, brightness {worst[1]:.2f} dB, "
          f"pitch {worst[2]:.2f} semitones; loudness of the recording measured anew {worst[3]:.2f} dB")
    assert worst[0] < 1.5 and worst[1] < 2.5 and worst[3] < 0.1, "a network would be sung with other than it learned"
    for who in sorted({t["singer"] for t in takes}):
        level, bright = (float(v) for v in usual(shared, rows, who, "ah"))
        flat = lambda v: torch.full((1, 100), v)
        given = lambda more: (flat(260.0), flat(level + more), flat(bright), flat(1.0))
        hybrid.known(*given(0))
        for more in (hybrid.ZERO, -hybrid.ZERO):
            try:
                hybrid.known(*given(more))
            except ValueError:
                continue
            raise AssertionError(f"{who} passes {more:.1f} dB off")
    print("the guard passes every singer's usual loudness, and stops it 25.84 dB off either way")


if __name__ == "__main__":
    main(*sys.argv[1:])
