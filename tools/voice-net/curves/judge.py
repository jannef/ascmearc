"""Whether what the network sings moves like real singers.

    judge.py SHARED PART RUN... [--only f6|f|m] [--heat 1.0] [--draws 2] [--also NAME=FOLDER ...]

For each RUN's best.pt: it sings every breath of PART, and the distributions of `moves.py` are laid beside the
real takes'. "real": the same singers' training takes, the ceiling. --also: curves measured from sound
(`<breath>.npz`: x, steps of a 50th of a second), such as the synth singing by its own rules.
"""

import argparse
import json
from pathlib import Path

import numpy as np
import torch

import moves
from net import Performer
from phrases import load


def frames(x):
    """Steps of a 50th of a second as frames of a hundredth."""
    t = np.arange(2 * len(x)) / 2 - 0.25
    return np.stack([np.interp(t, np.arange(len(x)), c) for c in x.T], 1)


def open_net(run, score, device):
    """`score`: how many numbers a step it is told; None: as its weights have it."""
    at = Path(run)
    kind = json.loads((at / "run.json").read_text())
    weights = torch.load(at / "best.pt", map_location=device, weights_only=True)
    net = Performer(score or weights["leave.weight"].shape[1] - int(kind["hidden"]), int(kind["hidden"]), int(kind["layers"])).to(device)
    net.load_state_dict(weights)
    return net


def perform(net, phrases, seed, heat, device, who=None):
    """The network's curves for each phrase, `who` in place of its own singer."""
    out = [None] * len(phrases)
    order = sorted(range(len(phrases)), key=lambda k: len(phrases[k].now))
    for at in range(0, len(order), 64):
        part = order[at : at + 64]
        width = max(len(phrases[k].now) for k in part)
        score = np.stack([np.pad(phrases[k].score, ((0, width - len(phrases[k].now)), (0, 0)), mode="edge") for k in part])
        now = np.stack([np.pad(phrases[k].now, (0, width - len(phrases[k].now)), mode="edge") for k in part])
        whose = net.who(torch.tensor([phrases[k].singer for k in part], device=device)) if who is None else who.expand(len(part), -1)
        x = net.sing(torch.tensor(score, device=device), torch.tensor(now, device=device), whose, seed + at, heat).cpu().numpy()
        for row, k in zip(x, part):
            out[k] = row[: len(phrases[k].now)]
    return out


def crowd(phrases, curves):
    return moves.gather(moves.of(p.notes, frames(x)) for p, x in zip(phrases, curves) if x is not None)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("shared")
    ask.add_argument("part")
    ask.add_argument("runs", nargs="*")
    ask.add_argument("--only")
    ask.add_argument("--heat", type=float, default=1.0)
    ask.add_argument("--draws", type=int, default=2)
    ask.add_argument("--first", type=int, default=0, help="the first draw's number: another set of draws")
    ask.add_argument("--also", nargs="*", default=[])
    ask.add_argument("--words", help="as in train.py: the marks are told, and the notes' own loudness is laid on what is sung")
    ask.add_argument("--csv", type=Path)
    ask = ask.parse_args()
    device = "cuda"
    torch.cuda.set_per_process_memory_fraction(0.12)
    if ask.words:
        from singers import load as told

        held, known = (told(ask.shared, {part}, ask.words, ask.only or "") for part in (ask.part, "train"))
        known = known[::5]
    else:
        held, known = (load(ask.shared, {part}, ask.only) for part in (ask.part, "train"))
    whole = lambda some, curves: [None if x is None else x + getattr(p, "laid", 0) for p, x in zip(some, curves)]
    real = crowd(held, whole(held, [p.curves for p in held]))
    sides = {"real, others": crowd(known, whole(known, [p.curves for p in known]))}
    for also in ask.also:
        name, folder = also.split("=")
        curves = [np.load(f)["x"] if (f := Path(folder) / f"{p.id}.npz").exists() else None for p in held]
        sides[name] = crowd(held, curves)
    for run in ask.runs:
        net = open_net(run, held[0].score.shape[1], device)
        each = [perform(net, held, 1000 * (ask.first + k) + 1, ask.heat, device) for k in range(ask.draws)]
        sides[Path(run).name] = crowd(held * ask.draws, whole(held * ask.draws, sum(each, [])))
    far = {name: moves.distances(side, real) for name, side in sides.items()}
    lines = [["measure", "unit", "real"] + [x for name in sides for x in (name, "distance")]]
    for name, unit in moves.NAMES.items():
        if name not in far["real, others"]:
            continue
        show = lambda v: f"{np.median(v):.1f} ({np.quantile(v, 0.1):.1f}..{np.quantile(v, 0.9):.1f})" if len(v) else "none"
        lines.append([name, unit, show(real[name])] + [x for s in sides for x in (show(sides[s][name]), f"{far[s][name]:.2f}")])
    lines.append(["mean distance", "", ""] + [x for s in sides for x in ("", f"{np.mean(list(far[s].values())):.3f}")])
    if ask.csv:
        ask.csv.write_text("\n".join(",".join(line) for line in lines) + "\n")
    wide = [max(len(line[k]) for line in lines) for k in range(len(lines[0]))]
    for line in lines:
        print("  ".join(x.ljust(w) for x, w in zip(line, wide)))
    print(f"{len(held)} breaths of {len({p.id.split('#')[0] for p in held})} takes")


if __name__ == "__main__":
    main()
