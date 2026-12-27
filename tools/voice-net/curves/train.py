"""Teaches the performer.

    train.py SHARED OUT --seed N [--hidden 128] [--layers 2] [--only f6 --from FILE] [--without TAKE,TAKE]

A rate of learning holds until the validation loss is shown to have stopped falling (`stopped`), then the
next lower one begins; the run ends when the last has stopped. OUT gets loss.csv, best.pt, and run.json.
"""

import argparse
import copy
import csv
import json
import os
import time
from pathlib import Path

import numpy as np
import torch

from net import Performer
from phrases import SINGERS, load

LOOK = 200  # steps between two looks at the validation loss
LONG = 400  # steps of a phrase heard at once
LOCK = Path(os.environ.get("PAUSE_WHILE", "no such file"))  # it rests while this file is there


def stopped(losses, enough=0.005):
    """Whether, over the last half of these looks (12 at least), the upper end of the one-sided 95 %
    interval of the fall is under `enough` nats for each 1000 steps, now and at the two looks before."""
    def one(y):
        y = np.array(y[-max(12, len(y) // 2) :])
        x = np.arange(len(y)) * LOOK / 1000
        slope, middle = np.polyfit(x, y, 1)
        rest = y - slope * x - middle
        # Looks a few apart are alike, so there are fewer free ones than there are looks.
        r = np.clip(np.corrcoef(rest[:-1], rest[1:])[0, 1], 0, 0.95)
        free = max(len(y) * (1 - r) / (1 + r), 3)
        error = np.sqrt((rest**2).mean() / free) / x.std()
        return -slope + 1.65 * error < enough
    return len(losses) >= 14 and all(one(losses[: len(losses) - k]) for k in range(3))


def batch(phrases, dice, device, long=LONG):
    """Phrases side by side, each from a step drawn, with the three curves' last steps before it."""
    width = min(max(len(p.now) for p in phrases), long)
    score = np.zeros((len(phrases), width, phrases[0].score.shape[1]), np.float32)
    now = np.zeros((len(phrases), width), np.float32)
    x = np.zeros((len(phrases), width + 3, 3), np.float32)
    there = np.zeros((len(phrases), width), np.float32)
    for k, p in enumerate(phrases):
        first = int(dice.integers(0, len(p.now) - width + 1)) if len(p.now) > width else 0
        n = min(len(p.now), width)
        score[k, :n], now[k, :n], there[k, :n] = p.score[first : first + n], p.now[first : first + n], 1
        before = np.concatenate([np.tile([[p.now[0], -30.0, 0.0]], (3, 1)), p.curves])
        x[k, : n + 3] = before[first : first + n + 3]
    who = torch.tensor([p.singer for p in phrases], device=device)
    return [torch.tensor(a, device=device) for a in (score, now, x, there)] + [who]


def loss_of(net, score, now, x, there, who, rough=0.0):
    """Nats a step. With `rough` it hears itself a little wrong, as it will when it sings."""
    move = (x[:, 3:] - x[:, 2:-1]) / net.moves
    heard = x
    if rough:
        size = rough * torch.tensor([0.06, 0.4, 0.4], device=x.device) * torch.rand(len(x), 1, 1, device=x.device)
        heard = x + torch.randn_like(x) * size
        move = (x[:, 3:] - heard[:, 2:-1]) / net.moves
    h = net.heard(heard[:, 2:-1], (heard[:, 1:-2], heard[:, :-3]), now)
    out, _ = net(score, net.who(who)[:, None].expand(-1, score.shape[1], -1), h)
    return (net.loss(out, move) * there).sum() / there.sum()


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("shared")
    ask.add_argument("out", type=Path)
    ask.add_argument("--seed", type=int, required=True)
    ask.add_argument("--hidden", type=int, default=128)
    ask.add_argument("--layers", type=int, default=2)
    ask.add_argument("--drop", type=float, default=0.15)
    ask.add_argument("--rough", type=float, default=1.0)
    ask.add_argument("--rates", type=float, nargs="+", default=[2e-3, 6e-4, 2e-4])
    ask.add_argument("--only")
    ask.add_argument("--from", dest="start", type=Path)
    ask.add_argument("--without", default="", help="takes it shall not have heard, nor their kin: `group` in split.csv")
    ask.add_argument("--resume", action="store_true", help="goes on from OUT/state.pt, written at each look")
    ask.add_argument("--words", help="the songs' sounds: the singers' lessons with all that INPUTS.md tells (`singers.py`)")
    ask.add_argument("--most", type=int, default=60000)
    ask = ask.parse_args()
    ask.out.mkdir(parents=True, exist_ok=True)
    torch.manual_seed(ask.seed)
    torch.set_num_threads(1)
    dice = np.random.default_rng(ask.seed)
    device = "cuda"
    torch.cuda.set_per_process_memory_fraction(0.12)
    if ask.words:
        from singers import load as told

        lessons, exam = (told(ask.shared, {part}, ask.words, printed=0.5) for part in ("train", "val"))
    else:
        lessons, exam = load(ask.shared, {"train"}), load(ask.shared, {"val"})
    if ask.without:
        group = {r["id"]: r["group"] for r in csv.DictReader(open(Path(ask.shared) / "split.csv"))}
        out = {group[take] for take in ask.without.split(",")}
        lessons = [p for p in lessons if group[p.id.split("#")[0]] not in out]
    if ask.only:
        lessons, exam = ([p for p in x if SINGERS[p.singer] == ask.only] for x in (lessons, exam))
    net = Performer(lessons[0].score.shape[1], ask.hidden, ask.layers, drop=ask.drop).to(device)
    if ask.start:
        net.load_state_dict(torch.load(ask.start, map_location=device, weights_only=True))
    slow = copy.deepcopy(net)  # the running mean of the weights, which is what is kept
    weights = sum(p.numel() for p in net.parameters())
    size = np.array([len(p.now) for p in lessons], float)
    tests = [batch(exam[k : k + 64], np.random.default_rng(0), device, 10**6) for k in range(0, len(exam), 64)]
    going = ask.resume and (ask.out / "state.pt").exists()
    log = open(ask.out / "loss.csv", "a" if going else "w", buffering=1)
    if not going:
        print("step,rate,train,validation,seconds", file=log)
    begin, step, best, looks, why = time.time(), 0, 1e9, 0, "stopped"

    def look():
        slow.eval()
        with torch.no_grad():
            each = [(loss_of(slow, *t).item(), t[3].sum().item()) for t in tests]
        return sum(a * n for a, n in each) / sum(n for _, n in each)

    if ask.start and not going:  # what it knew before; gone on, the best so far is kept
        best = look()
        torch.save(slow.state_dict(), ask.out / "best.pt")
        print(f"0,0,nan,{best:.4f},0", file=log)
    kept, was = ask.out / "state.pt", None
    if ask.resume and kept.exists():
        was = torch.load(kept, map_location=device, weights_only=False)
        step, best, looks = was["step"], was["best"], was["looks"]
        begin -= was["seconds"]
        slow.load_state_dict(was["slow"])
        dice.bit_generator.state = was["dice"]
        torch.set_rng_state(was["chance"][0].cpu())
        torch.cuda.set_rng_state(was["chance"][1].cpu())
    for turn, rate in enumerate(ask.rates):
        if was and turn < was["turn"]:
            continue
        tool = torch.optim.AdamW(net.parameters(), lr=rate, weight_decay=0.01)
        seen, losses = [], []
        if was and turn == was["turn"]:
            net.load_state_dict(was["net"])
            tool.load_state_dict(was["tool"])
            seen = was["seen"]
        while not stopped(seen):
            if step >= ask.most:
                why = "NOT CONVERGED: the most steps"
                break
            while LOCK.exists():
                time.sleep(20)
            net.train()
            for _ in range(LOOK):
                pick = dice.choice(len(lessons), 48, p=size / size.sum())
                loss = loss_of(net, *batch([lessons[k] for k in pick], dice, device), rough=ask.rough)
                tool.zero_grad(set_to_none=True)
                loss.backward()
                torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
                tool.step()
                losses.append(loss.detach())
                keep = min(0.998, 0.9 + step / 1000)
                with torch.no_grad():
                    for a, b in zip(slow.parameters(), net.parameters()):
                        a.lerp_(b, 1 - keep)
                step += 1
            now = look()
            looks += 1
            seen.append(now)
            print(f"{step},{rate},{torch.stack(losses[-LOOK:]).mean().item():.4f},{now:.4f},{time.time() - begin:.0f}", file=log)
            if now < best:
                best = now
                torch.save(slow.state_dict(), ask.out / "best.pt")
            whole = {"net": net.state_dict(), "slow": slow.state_dict(), "tool": tool.state_dict(), "seen": seen, "turn": turn, "step": step, "best": best, "looks": looks,
                     "seconds": time.time() - begin, "dice": dice.bit_generator.state, "chance": (torch.get_rng_state(), torch.cuda.get_rng_state())}
            torch.save(whole, ask.out / "state.part")
            (ask.out / "state.part").replace(kept)
        if turn + 1 < len(ask.rates):
            net.load_state_dict(torch.load(ask.out / "best.pt", map_location=device, weights_only=True))
            slow = copy.deepcopy(net)
    of = {**{k: str(v) for k, v in vars(ask).items()}, "weights": weights, "best": best, "steps": step, "looks": looks, "end": why,
          "seconds": round(time.time() - begin), "lessons": len(lessons), "minutes": round(size.sum() / 50 / 60, 1), "exam": len(exam)}
    (ask.out / "run.json").write_text(json.dumps(of, indent=1) + "\n")
    print(json.dumps(of))


if __name__ == "__main__":
    os.environ.setdefault("OMP_NUM_THREADS", "1")
    main()
