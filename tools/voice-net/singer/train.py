"""Trains one rung of `hybrid.py` on all singers.

    python train.py MATERIAL.pt OUT_DIR NAME KIND SEED [--from CHECKPOINT] [--only SINGER] [--steps N] [--listeners]

Every 1000 steps the distance on the same 64 seconds of validation takes is written to NAME.csv and
the best network kept. It ends when the best has not fallen by half a percent for 12 looks, or at
`--steps`; which of the two is written at the end.
"""
import argparse
import csv
import glob
import pathlib
import time

import torch

import hybrid
from measure import HOP, RATE

LONG = 2 * RATE // HOP


class Takes:
    """All takes; excerpts are drawn by their length, so that every second counts alike."""

    def __init__(self, takes, singers):
        takes = [t for t in takes if t["vowel"] != "song"]
        self.takes, self.singers = takes, singers
        self.sound = torch.cat([t["sound"] for t in takes])  # two gigabytes: not on the card
        join = lambda key: torch.cat([t[key] for t in takes]).cuda()
        self.f0, self.level, self.bright, self.unlike = (join(k) for k in ("f0", "level", "bright", "unlike"))
        self.at = torch.tensor([0] + [len(t["sound"]) for t in takes]).cumsum(0)
        self.frame = torch.tensor([0] + [len(t["f0"]) for t in takes]).cumsum(0)
        self.long = torch.tensor([len(t["sound"]) // HOP for t in takes])

    def draw(self, count, generator=None, frames=LONG):
        odds = (self.long - frames).clamp(min=0).float()
        which = torch.multinomial(odds, count, True, generator=generator)
        start = (torch.rand(count, generator=generator) * odds[which]).long()
        return self.cut(which, start, frames)

    def cut(self, which, start, frames):
        f = (self.frame[which] + start)[:, None] + torch.arange(frames)
        s = (self.at[which] + start * HOP)[:, None] + torch.arange(frames * HOP)
        f = f.cuda()
        vowel = torch.tensor(["aeiou".index(self.takes[k]["vowel"]) for k in which])
        who = torch.tensor([self.singers.index(self.takes[k]["singer"]) for k in which])
        shares = torch.nn.functional.one_hot(vowel, hybrid.VOWELS).float().cuda()[:, None].expand(-1, frames, -1)
        given = (self.f0[f].float(), self.level[f], self.bright[f], (self.unlike[f] < 0.25).float(), shares,
                 torch.nn.functional.one_hot(who, len(self.singers)).float().cuda())
        return self.sound[s].cuda().float() / 32767, given


def main():
    parser = argparse.ArgumentParser()
    for name in ("material", "out", "name", "kind"):
        parser.add_argument(name)
    parser.add_argument("seed", type=int)
    parser.add_argument("--start")
    parser.add_argument("--only")
    parser.add_argument("--steps", type=int, default=200000)
    parser.add_argument("--batch", type=int, default=16)
    parser.add_argument("--frames", type=int, default=LONG, help="of an excerpt, 200 a second")
    parser.add_argument("--rate", type=float, default=1e-3)
    parser.add_argument("--memory", type=float, default=5.0, help="GB at most")
    parser.add_argument("--listeners", action="store_true")
    a = parser.parse_args()
    out = pathlib.Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    torch.manual_seed(a.seed)
    torch.backends.cudnn.benchmark = True
    torch.cuda.set_per_process_memory_fraction(a.memory / 16)  # the card is shared
    takes = [t for part in sorted(glob.glob(a.material + ".*")) for t in torch.load(part)]
    singers = sorted({t["singer"] for t in takes})
    if a.only:
        takes = [t for t in takes if t["singer"] == a.only]
    learn, check = (Takes([t for t in takes if t["part"] == part], singers) for part in ("train", "val"))
    del takes
    generator = torch.Generator().manual_seed(0)
    exam = [check.draw(16, generator) for _ in range(2)]
    voice = hybrid.Voice(a.kind, len(singers)).cuda()
    if a.start:
        before = torch.load(a.start)
        known = before["net"]
        if a.kind == "full" and not any(k.startswith("net.free.") for k in known):
            known = {k.replace("net.", "net.free.", 1): v for k, v in known.items()}
        print("taken over:", voice.load_state_dict(known, strict=False).missing_keys[:4], "... are new")
    print(sum(p.numel() for p in voice.parameters()), "weights;", len(learn.takes), "takes", flush=True)
    adam = torch.optim.AdamW(voice.parameters(), a.rate, (0.8, 0.99), weight_decay=1e-4)
    listeners = None
    if a.listeners:
        import listeners as heard

        listeners = heard.Listeners().cuda()
        if a.start and "listeners" in before:
            listeners.load_state_dict(before["listeners"])
        hear = torch.optim.AdamW(listeners.parameters(), 2e-4, (0.8, 0.99))
    decay = 0.9999 if a.kind == "full" else 0.999
    kept = {k: v.detach().clone() for k, v in voice.state_dict().items()}
    log = csv.writer(open(out / f"{a.name}.csv", "w"))
    log.writerow(["step", "seconds", "training", "validation", "listeners", "match"])
    best, since, total, begun = 1e9, 0, [0.0, 0.0, 0.0], time.time()
    ended = "stopped at the last step: NOT shown to have ended"
    warm = 1000
    for step in range(1, a.steps + 1):
        for group in adam.param_groups:
            group["lr"] = a.rate * min(1, step / warm) * 0.5 ** (step / 60000)
        real, given = learn.draw(a.batch, frames=a.frames)
        ours = voice(*given)
        loss = near = hybrid.distance(ours, real)
        if listeners is not None:
            # Three quarters of a second, not at the ends, which have no context.
            begin = int(torch.randint(20 * HOP, (a.frames - 20) * HOP - 32768, ()))
            cut = slice(begin, begin + 32768)
            told = listeners.teach(real[:, cut], ours[:, cut].detach())
            hear.zero_grad()
            told.backward()
            torch.nn.utils.clip_grad_norm_(listeners.parameters(), 10.0)
            hear.step()
            fool, match = listeners.judge(real[:, cut], ours[:, cut])
            loss = 15 * near + fool + 2 * match
            total[1] += float(told)
            total[2] += float(match)
        adam.zero_grad()
        loss.backward()
        size = torch.nn.utils.clip_grad_norm_(voice.parameters(), 5.0 if listeners is None else 100.0)
        if not torch.isfinite(size):
            print("step", step, "skipped: not finite", flush=True)
            continue
        adam.step()
        total[0] += near.item()
        with torch.no_grad():
            for k, v in voice.state_dict().items():
                if v.is_floating_point():
                    kept[k].lerp_(v, 1 - min(decay, step / (step + 100)))
        if step % 1000 == 0:
            now = {k: v.clone() for k, v in voice.state_dict().items()}
            voice.load_state_dict(kept)
            voice.eval()
            with torch.no_grad():
                torch.manual_seed(1)
                far = sum(float(hybrid.distance(voice(*given), real)) for real, given in exam) / len(exam)
            torch.manual_seed(a.seed * 1000003 + step)
            state = {"net": {k: v.cpu() for k, v in kept.items()}, "kind": a.kind, "singers": singers, "step": step, "validation": far}
            if listeners is not None:
                state["listeners"] = {k: v.cpu() for k, v in listeners.state_dict().items()}
            torch.save(state, out / f"{a.name}.last.pt")
            voice.load_state_dict(now)
            voice.train()
            log.writerow([step, round(time.time() - begun)] + [round(x, 4) for x in (total[0] / 1000, far, total[1] / 1000, total[2] / 1000)])
            print(step, round(time.time() - begun), f"{total[0] / 1000:.4f} {far:.4f} {total[1] / 1000:.3f} {total[2] / 1000:.3f}", flush=True)
            total = [0.0, 0.0, 0.0]
            if far < best * 0.995:
                best, since = far, 0
                torch.save(state, out / f"{a.name}.pt")
            else:
                since += 1
                # With listeners the distance is no longer the aim, and no reason to end.
                if since >= 12 and listeners is None:
                    ended = "ended: no better for 12 looks"
                    break
    print(ended, "best", round(best, 4), flush=True)


if __name__ == "__main__":
    main()
