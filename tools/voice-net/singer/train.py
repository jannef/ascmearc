"""Trains one rung of `hybrid.py` on all singers.

    python train.py MATERIAL.pt OUT_DIR NAME KIND SEED [--from CHECKPOINT] [--only SINGER] [--steps N] [--listeners]

Every 500 steps the distance on the same 256 seconds of validation takes is written to NAME.csv and
the best network kept. The rate stands until it is shown that less than `WORTH` in 10,000 steps is left
to win; then it falls to a fifth, and when that is shown again, the run has ended. A run stopped at
`--steps`, or by hand, has not, and says so.
"""
import argparse
import csv
import glob
import math
import pathlib
import time
import tomllib

import torch

import gaps
import hybrid
from material import curves
from measure import HOP, RATE

LONG = 2 * RATE // HOP
TOLD = ["breath"]  # after the vowels: `../INPUTS.md`, the sound network's row 1
HIGH = 78.5  # key: from G5 on the lessons grow few (44 s of G5, 12 of G sharp 5, 3 over it, of 4.4 hours)
LESSONS = tomllib.loads((pathlib.Path(__file__).parent / "lessons.toml").read_text())
EVERY = 500
WORTH = 0.005


def fastest(course):
    """The largest rate (in 10,000 steps) at which the distance may still be falling: the upper end of
    the one-sided 95 % interval of a line through ten blocks, over the last 30 looks or the last half
    (the search's own test, `xtask/src/voice/stop.rs` of #4384)."""
    block = max(len(course) // 2, 30) // 10
    if len(course) < 10 * block:
        return math.inf
    means = [sum(course[k : k + block]) / block for k in range(len(course) - 10 * block, len(course), block)]
    at = [(k - 4.5) * block * EVERY / 10000 for k in range(10)]
    level, wide = sum(means) / 10, sum(a * a for a in at)
    rise = sum(a * (m - level) for a, m in zip(at, means)) / wide
    rest = sum((m - level - rise * a) ** 2 for a, m in zip(at, means))
    return -rise + 1.86 * math.sqrt(rest / 8 / wide)


def ended(course):
    """Shown now, and also 10 and 20 looks ago: asked often enough, a test passes once by luck."""
    return len(course) > 20 and all(fastest(course[: len(course) - back]) < WORTH for back in (0, 10, 20))


def account(voice, adam, slopes, parts):
    """What stands where when a step is not finite: the first thing to read afterwards."""
    print("  the distance, and the movement's:", *parts)
    worst = lambda named: sorted(((float(x.abs().max()), n) for n, x in named), key=lambda q: -math.inf if q[0] != q[0] else -q[0])[:4]
    print("  largest slopes:", worst(slopes))
    print("  largest weights:", worst(voice.named_parameters()))
    names = [n for n, _ in voice.named_parameters()]
    for key in ("exp_avg", "exp_avg_sq"):
        print(f"  largest {key}:", worst((n, adam.state[p][key]) for n, p in zip(names, voice.parameters()) if p in adam.state), flush=True)


class Takes:
    """All takes; excerpts are drawn by their length, so that every second counts alike."""

    def __init__(self, takes, singers):
        takes = [t for t in takes if t["vowel"] != "song"]
        self.takes, self.singers = takes, singers
        self.sound = torch.cat([t["sound"] for t in takes])  # two gigabytes: not on the card
        join = lambda key: torch.cat([t[key] for t in takes]).cuda()
        self.f0, self.level, self.bright, self.unlike = (join(k) for k in ("f0", "level", "bright", "unlike"))
        self.fixed = self.over() if all("clear" in t for t in takes) else None
        self.air = join("air") if hybrid.CONTROLS > 4 + hybrid.VOWELS else None
        self.at = torch.tensor([0] + [len(t["sound"]) for t in takes]).cumsum(0)
        self.frame = torch.tensor([0] + [len(t["f0"]) for t in takes]).cumsum(0)
        self.long = torch.tensor([len(t["sound"]) // HOP for t in takes])

    def over(self):
        """Where the lessons count brightness over 1500 Hz whatever the pitch (`edge.py`): how much more that is, a vowel and a whole key, than over the edge that moves
        with the pitch, the middle of what women's notes have. For curves moved up, whose own count was taken lower down. A key with under a second takes the nearest that has more."""
        self.clear = torch.cat([t["clear"] for t in self.takes]).cuda()
        woman = torch.cat([torch.full((len(t["f0"]),), t["singer"][0] == "f") for t in self.takes]).cuda()
        vowel = torch.cat([torch.full((len(t["f0"]),), "aeiou".index(t["vowel"])) for t in self.takes]).cuda()
        key = (69 + 12 * torch.log2(self.f0.clamp(min=20).float() / 440)).round()
        sung = woman & (self.unlike < 0.25) & (self.level > self.level.max() - 45)
        more = torch.full((5, 128), float("nan"))
        for v in range(5):
            for k in range(48, 100):
                here = sung & (vowel == v) & (key == k)
                if here.sum() > 200:
                    more[v, k] = (self.bright - self.clear)[here].median()
            known = torch.nonzero(~more[v].isnan())[:, 0]
            more[v] = more[v][known[(torch.arange(128)[:, None] - known[None]).abs().argmin(1)]]
        print("brightness over 1500 Hz, dB more than over the moving edge, keys 74 to 88:", *(f"{x} {more[v, 74:89].numpy().round(1)}" for v, x in enumerate("aeiou")), sep="\n  ", flush=True)
        return more.cuda()

    def pick(self, count, generator=None, frames=LONG, high=1.0, low=None):
        """Which takes, and from which frame. With `high` an excerpt all of high notes comes so many times as often; with `low`, (times, key), one all of notes under the key."""
        odds = (self.long - frames).clamp(min=0).float()
        many = count if high == 1 and not low else 16 * count
        which = torch.multinomial(odds, many, True, generator=generator)
        start = (torch.rand(many, generator=generator) * odds[which]).long()
        if many == count:
            return which, start
        at = ((self.frame[which] + start)[:, None] + torch.arange(0, frames, 8)).cuda()
        share = ((self.f0[at] > 440 * 2 ** ((HIGH - 69) / 12)) & (self.unlike[at] < 0.25)).float().mean(1).cpu()
        odds = 1 + (high - 1) * share
        if low:
            odds = odds + (low[0] - 1) * ((self.f0[at] < 440 * 2 ** ((low[1] - 0.5 - 69) / 12)) & (self.unlike[at] < 0.25)).float().mean(1).cpu()
        kept = torch.multinomial(odds, count, False, generator=generator)
        return which[kept], start[kept]

    def draw(self, count, generator=None, frames=LONG, high=1.0, low=None):
        return self.cut(*self.pick(count, generator, frames, high, low), frames)

    def raised(self, count, frames=LONG):
        """A woman's curves moved up, to anywhere from E5 to D6 at their middle: there are hardly any recordings there, so no sound is given, only what is asked."""
        women = torch.tensor([t["singer"][0] == "f" for t in self.takes])
        which = torch.multinomial((self.long - frames).clamp(min=0).float() * women, count, True)
        start = (torch.rand(count) * (self.long[which] - frames)).long()
        _, (f0, *rest) = self.cut(which, start, frames)
        key = 76 + 10 * torch.rand(count, 1, device=f0.device)
        f0 = f0 * 440 * 2 ** ((key - 69) / 12) / f0.median(1, keepdim=True).values
        if self.fixed is not None:
            f = (self.frame[which] + start)[:, None] + torch.arange(frames)
            now = (69 + 12 * torch.log2(f0.clamp(min=20) / 440)).round().long().clamp(0, 127)
            rest[1] = self.clear[f.cuda()] + self.fixed[rest[3][..., : hybrid.VOWELS].argmax(-1), now]
        return f0, *rest

    def cut(self, which, start, frames):
        f = (self.frame[which] + start)[:, None] + torch.arange(frames)
        s = (self.at[which] + start * HOP)[:, None] + torch.arange(frames * HOP)
        f = f.cuda()
        vowel = torch.tensor(["aeiou".index(self.takes[k]["vowel"]) for k in which])
        who = torch.tensor([self.singers.index(self.takes[k]["singer"]) for k in which])
        shares = torch.nn.functional.one_hot(vowel, hybrid.VOWELS).float().cuda()[:, None].expand(-1, frames, -1)
        if self.air is not None:
            told = (torch.rand(len(which), 1) < 0.8).cuda()  # one lesson in five says nothing
            shares = torch.cat([shares, (self.air[f] * told / 8)[..., None]], -1)
        given = (self.f0[f].float(), self.level[f], self.bright[f], (self.unlike[f] < 0.25).float(), shares,
                 torch.nn.functional.one_hot(who, len(self.singers)).float().cuda())
        return self.sound[s].cuda().float() / 32767, given


def off(ours, f0, level, bright, fixed=False):
    """How far a sound lies from the loudness and the brightness it was asked for, both as the curves are measured, in units of 8.7 dB. A tenth of a second at
    each end has no whole context, and what is 25 dB under the excerpt's loudest is not counted."""
    total = 0
    for x, f, l, b in zip(ours, f0, level, bright):
        loud, clear = curves(x, None if fixed else f)
        here = l > l.max() - 25
        here[:20] = here[-20:] = False
        if here.any():
            total = total + (loud[: len(l)] - l)[here].abs().mean() + 0.5 * (clear[: len(b)] - b)[here].abs().mean()
    return total / len(ours) / 8.686


def main():
    parser = argparse.ArgumentParser()
    for name in ("material", "out", "name", "kind"):
        parser.add_argument(name)
    parser.add_argument("seed", type=int)
    parser.add_argument("--start")
    parser.add_argument("--resume", action="store_true", help="goes on from OUT/NAME.state.pt, as if never stopped")
    parser.add_argument("--only")
    parser.add_argument("--steps", type=int, default=200000)
    parser.add_argument("--batch", type=int, default=16)
    parser.add_argument("--frames", type=int, default=LONG, help="of an excerpt, 200 a second")
    parser.add_argument("--rate", type=float, default=1e-3)
    parser.add_argument("--memory", type=float, default=5.0, help="GB at most")
    parser.add_argument("--listeners", action="store_true")
    parser.add_argument("--press", action="store_true", help="folds that may shut harder than today's")
    parser.add_argument("--reach", action="store_true", help="convolutions in the recurrence's place (`free`)")
    parser.add_argument("--ceiling", action="store_true", help="bounds on the gains, so that no draw overflows (`free`)")
    parser.add_argument("--airy", action="store_true", help="a breath that may be as good as white before the mouth")
    parser.add_argument("--still", type=int, default=0, help="so many of them hold through an excerpt")
    parser.add_argument("--windows", default="256,512,1024,2048,4096", help="of the distance; low notes ask for too much noise in the short ones (`../brass/README.md`)")
    parser.add_argument("--movement", type=float, default=0, help="the weight of the movement's own distance")
    parser.add_argument("--guard", action="store_true", help="sings under the guard while it learns, and its standing noises end at 2 (`free`)")
    parser.add_argument("--hold", type=pathlib.Path, help="a file of groups of takes to leave unlearned, to judge on")
    parser.add_argument("--within", type=float, default=0, help="the weight of a cost on outputs past their everyday range: at the ceiling they have no slope to come back by, and a sound bursts (`free`)")
    parser.add_argument("--own", type=float, default=1.0, help="how much of the two draws' own distance counts: a little under 1 brings a runaway draw back (`hybrid.distance`)")
    parser.add_argument("--chance", type=int, default=0, help="noises among the controls, to make life of")
    parser.add_argument("--told", action="store_true", help="the inputs after the vowels too, from material that has them (`again.py`)")
    parser.add_argument("--high", type=float, default=1.0, help="excerpts of notes from G5 up come so many times as often")
    parser.add_argument("--bands", action="store_true", help="the common distance by the ear's half bands and not bin by bin, so that the lowest partials are heard (`hybrid.distance`)")
    parser.add_argument("--noise", type=float, default=0, help="the weight of the noise's own measure: over held notes under 350 Hz the noise is judged by itself, between the partials, and not by the common distance (`gaps.py`)")
    parser.add_argument("--slowed", type=float, nargs="?", default=0.0, const=LESSONS["chance"]["speed"], help="the moving chance no faster than people's partials move, Hz: without a number `[chance]` of lessons.toml")
    parser.add_argument("--low", type=float, nargs=2, metavar=("TIMES", "KEY"), help="excerpts of notes under this key come so many times as often")
    parser.add_argument("--tone", type=float, default=0, help="the weight of the first partials' own measure under low held notes (`gaps.partials`)")
    parser.add_argument("--raised", type=int, default=0, help="so many excerpts more with a woman's curves moved up, judged by loudness and brightness alone")
    a = parser.parse_args()
    if a.told:
        hybrid.CONTROLS = 4 + hybrid.VOWELS + len(TOLD)
    out = pathlib.Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    torch.manual_seed(a.seed)
    torch.backends.cudnn.benchmark = True
    torch.cuda.set_per_process_memory_fraction(a.memory / 16)  # the card is shared
    takes = [t for part in sorted(glob.glob(a.material + ".*")) for t in torch.load(part)]
    for t in takes:
        if t.get("scale") != "shared":
            t["level"] = t["level"] + hybrid.ZERO  # material measured before 2026-12-26 01:32
    singers = sorted({t["singer"] for t in takes})
    if a.only:
        takes = [t for t in takes if t["singer"] == a.only]
    held = set(a.hold.read_text().split()) if a.hold else set()
    takes = [t for t in takes if t["group"] not in held]
    learn, check = (Takes([t for t in takes if t["part"] == part], singers) for part in ("train", "val"))
    del takes
    generator = torch.Generator().manual_seed(0)
    exam = [check.draw(16, generator) for _ in range(8)]
    voice = hybrid.Voice(a.kind, len(singers), a.chance, a.press, a.still, a.airy, a.reach, a.ceiling).cuda()
    voice.guard = a.guard
    voice.speed = a.slowed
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
    file = open(out / f"{a.name}.csv", "a" if a.resume else "w")
    log = csv.writer(file)
    if not a.resume:
        log.writerow(["step", "seconds", "training", "validation", "fastest", "listeners", "match"])
    best, course, slow, total, begun = 1e9, [], 1.0, [0.0, 0.0, 0.0], time.time()
    end = "STOPPED at the last step, not shown to have ended;"
    warm = 1000
    first, dead = 1, 0
    if a.resume:
        if a.listeners:
            raise SystemExit("--resume does not hold the listeners")
        was = torch.load(out / f"{a.name}.state.pt", weights_only=False)
        voice.load_state_dict(was["voice"])
        adam.load_state_dict(was["adam"])
        kept = {k: v.cuda() for k, v in was["kept"].items()}
        best, course, slow, first = was["best"], was["course"], was["slow"], was["step"] + 1
        begun -= was["seconds"]
        torch.manual_seed(a.seed * 1000003 + was["step"])
        print("goes on from step", was["step"], flush=True)
    windows = tuple(int(w) for w in a.windows.split(","))
    for step in range(first, a.steps + 1):
        for group in adam.param_groups:
            group["lr"] = a.rate * min(1, step / warm) * slow
        real, given = learn.draw(a.batch, frames=a.frames, high=a.high, low=a.low)
        if a.within:
            voice.net.past = []
        if a.noise:
            here = gaps.held(given[0], given[3])
            (ours, breath), (other, breath2) = voice(*given, twice=True, apart=gaps.shares(here, hybrid.SIZES[a.kind]))
        else:
            ours, other = voice(*given, twice=True)
        loss = near = hybrid.distance(ours, real, other, windows, own=a.own, bands=a.bands)
        if a.movement:
            course_of = hybrid.movement(ours, real, other, a.own)
            loss = loss + a.movement * course_of
            total[2] += float(course_of)
        if a.noise and here.any():
            only = gaps.apart(breath, real, breath2, given[0], here, a.own)
            loss = loss + a.noise * here.float().mean() * only
            total[1] += float(only)
        if a.tone:
            under = here if a.noise else gaps.held(given[0], given[3])
            if under.any():
                loss = loss + a.tone * under.float().mean() * gaps.apart(ours, real, other, given[0], under, a.own, gaps.partials)
        if a.raised:
            asked = learn.raised(a.raised, a.frames)
            loss = loss + off(voice(*asked), *asked[:3], learn.fixed is not None)
        if a.within:
            loss = loss + a.within * sum(voice.net.past)
            voice.net.past = None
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
        # Copies of the slopes would cost a step's time: only their largest, before they are cut.
        slopes = [(n, p.grad.detach().abs().max()) for n, p in voice.named_parameters() if p.grad is not None]
        size = torch.nn.utils.clip_grad_norm_(voice.parameters(), 5.0 if listeners is None else 100.0)
        if not torch.isfinite(size):
            dead += 1
            print("step", step, "skipped: not finite", flush=True)
            if dead == 1:
                account(voice, adam, slopes, (float(near), float(loss)))
                torch.save({"voice": voice.state_dict(), "adam": adam.state_dict(), "step": step}, out / f"{a.name}.broken-{step}.pt")
            if dead >= 20:
                raise SystemExit(f"BROKEN: {dead} steps in a row are not finite; {a.name}.state.pt is the last whole one")
            continue
        dead = 0
        adam.step()
        total[0] += near.item()
        with torch.no_grad():
            for k, v in voice.state_dict().items():
                if v.is_floating_point():
                    kept[k].lerp_(v, 1 - min(decay, step / (step + 100)))
        if step % EVERY == 0:
            now = {k: v.clone() for k, v in voice.state_dict().items()}
            voice.load_state_dict(kept)
            voice.eval()
            with torch.no_grad():
                torch.manual_seed(1)
                far = 0
                for real, given in exam:
                    ours, other = voice(*given, twice=True)
                    far += float(hybrid.distance(ours, real, other, bands=a.bands)) / len(exam)
            torch.manual_seed(a.seed * 1000003 + step)
            state = {"net": {k: v.cpu() for k, v in kept.items()}, "kind": a.kind, "chance": a.chance, "press": a.press, "still": a.still, "airy": a.airy, "reach": a.reach, "ceiling": a.ceiling, "told": TOLD if a.told else [], "speed": voice.speed, "singers": singers, "step": step, "validation": far}
            if listeners is not None:
                state["listeners"] = {k: v.cpu() for k, v in listeners.state_dict().items()}
            torch.save(state, out / f"{a.name}.last.pt")
            voice.load_state_dict(now)
            voice.train()
            course.append(far)
            row = [round(x, 4) for x in (total[0] / EVERY, far, fastest(course), total[1] / EVERY, total[2] / EVERY)]
            log.writerow([step, round(time.time() - begun)] + row)
            file.flush()
            print(step, round(time.time() - begun), *row, flush=True)
            total = [0.0, 0.0, 0.0]
            if far < best:
                best = far
                torch.save(state, out / f"{a.name}.pt")
            if listeners is None:
                whole = {"voice": now, "adam": adam.state_dict(), "kept": kept, "step": step, "best": best, "course": course, "slow": slow, "seconds": time.time() - begun}
                torch.save(whole, out / f"{a.name}.state.part")
                (out / f"{a.name}.state.part").replace(out / f"{a.name}.state.pt")
            # With listeners the distance is no longer the aim, and no reason to end.
            if listeners is None and ended(course):
                if slow < 1:
                    end = "ENDED: shown that nothing worth having is left;"
                    break
                print("the rate falls to a fifth", flush=True)
                slow, course = 0.2, []
    print(end, "best", round(best, 4), flush=True)


if __name__ == "__main__":
    main()
