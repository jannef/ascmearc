"""Whether the network repeats what it learned from: how near its held notes' pitch lies to the nearest stretch
of any training take, beside how near a real held-out take's does.

    copies.py SHARED PART RUN...
"""

import sys

import numpy as np
import torch

from judge import open_net, perform
from phrases import load

LONG = 50  # steps: a second of a held note


def stretches(phrases, curves):
    """Every second of held notes, off its own middle, in cents."""
    out = []
    for p, x in zip(phrases, curves):
        for on, off, key in p.notes // [2, 2, 1]:
            for at in range(int(on) + 8, int(off) - LONG - 3, 5):
                y = 100 * (x[at : at + LONG, 0] - key)
                out.append(y - np.median(y))
    return np.array(out)


def nearest(some, known):
    """For each, the root mean square distance to the nearest known one, over its own movement."""
    some, known = (torch.tensor(a, dtype=torch.float32, device="cuda") for a in (some, known))
    near = torch.cat([torch.cdist(part, known).min(1).values for part in some.split(256)]) / LONG**0.5
    return (near / some.std(1).clamp(min=3)).cpu().numpy()


def main(shared, part, runs):
    torch.cuda.set_per_process_memory_fraction(0.12)
    held, taught = load(shared, {part}, "f"), load(shared, {"train"}, "f")
    known = stretches(taught, [p.curves for p in taught])
    show = lambda name, x: print(f"{name:14} median {np.median(x):.2f}, nearest twentieth under {np.quantile(x, 0.05):.2f}, {len(x)} seconds")
    show("real", nearest(stretches(held, [p.curves for p in held]), known))
    for run in runs:
        sung = perform(open_net(run, held[0].score.shape[1], "cuda"), held, 1, 1.0, "cuda")
        show(run.split("/")[-1], nearest(stretches(held, sung), known))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
