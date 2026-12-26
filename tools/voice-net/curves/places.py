"""What the performer's places carry: each woman's place, and blends, sing the same scores; the vibrato that comes of
it beside the real singers' (`HABITS.md`). On the processor.

    places.py SHARED RUN... [--blends SINGER:SHARE,SINGER:SHARE ...] [--count 48]
"""

import argparse

import numpy as np
import torch

from habits import by_take
from judge import open_net, perform
from phrases import MANNERS, SINGERS, load

ASK = ("vibrato", "slow_forte")
SHOWN = ("vibrato rate", "vibrato depth", "tremble", "attack", "release")


def middles(rows):
    out = []
    for name in SHOWN:
        v = [r[3][name] for r in rows if name in r[3]]
        out.append(np.median(v) if v else np.nan)
    return np.array(out)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("shared")
    ask.add_argument("runs", nargs="+")
    ask.add_argument("--blends", nargs="*", default=[])
    ask.add_argument("--count", type=int, default=48)
    ask = ask.parse_args()
    torch.set_num_threads(4)
    held = [p for p in load(ask.shared, {"train"}, "f") if MANNERS[int(p.score[0, -len(MANNERS) :].argmax())] in ASK]
    women = sorted({p.singer for p in held})
    real = np.array([middles(by_take([p for p in held if p.singer == w])) for w in women])
    pick = [held[k] for k in np.random.default_rng(1).permutation(len(held))[: ask.count]]
    show = lambda x: " ".join(f"{v:8.2f}" for v in x)
    print("who                          ", " ".join(SHOWN))
    for w, x in zip(women, real):
        print(f"real {SINGERS[w]:24s}", show(x))
    for run in ask.runs:
        net = open_net(run, held[0].score.shape[1], "cpu")
        sung = np.array([middles(by_take(pick, perform(net, pick, 1, 1.0, "cpu", net.who.weight[w][None].detach()))) for w in women])
        for w, x in zip(women, sung):
            print(f"{run[-8:]} {SINGERS[w]:20s}", show(x))
        print("correlation with the real    ", show([np.corrcoef(a, b)[0, 1] for a, b in zip(real.T, sung.T)]))
        for text in ask.blends:
            parts = [(s.split(":")[0], float(s.split(":")[1])) for s in text.split(",")]
            at = sum(net.who.weight[SINGERS.index(s)] * share for s, share in parts)[None].detach()
            print(f"{run[-8:]} {text:20s}", show(middles(by_take(pick, perform(net, pick, 1, 1.0, "cpu", at)))))


if __name__ == "__main__":
    main()
