"""The clearer vowels, taught to the voice itself (`../words/README.md`, "The clearer vowels, taught to the voice itself").

    python clear.py MATERIAL.pt START.pt PLAIN.pt OUT_DIR NAME SEED [--steps 8000] [--memory 4]

The teacher is what sings today: START with `coloured` of `sung_words.py` over it, which asks the plain mouth of PLAIN. The pupil is START with
a place more for each vowel of `MORE`, and asks no one. Both get the same curves, taken from training takes, and the same chance; compared
is the filter itself, tone and breath, so no sound is made and none leaps. Half of each batch has the vowels of `MORE`, held or gliding from one to another; the
other half the five old places, where the pupil is to stay as START was. From the takes come pitch, loudness and brightness alone.
"""
import argparse
import csv
import glob
import pathlib
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "words"), str(HERE.parent / "curves")]

import torch

import hybrid
import measure
import said
import signs
import train
from measure import HOP, RATE
from sing import OURS, load
from sung_words import coloured

MORE = "a ɑ e i o u ɛ ɔ ɪ ʊ ə ɐ e\u032f y ʏ ø œ æ ʌ ɜ".split()  # ɑ is sung as a, and has a place only so that every sign has one
BANDS = 7
FLOOR = 1e-3  # of a frame's strongest: 60 dB under it nothing counts


def path(count, frames, generator):
    """[count, frames, MORE]: one vowel held, or up to six, each gliding to the next in 30 to 250 ms."""
    out = torch.zeros(count, frames, len(MORE))
    t = torch.arange(frames) * HOP / RATE
    for k in range(count):
        many = 1 if torch.rand((), generator=generator) < 0.4 else int(torch.randint(2, 7, (), generator=generator))
        which = torch.randint(len(MORE), (many,), generator=generator)
        at = torch.sort(torch.rand(many - 1, generator=generator) * frames * HOP / RATE).values
        over = 0.03 + 0.22 * torch.rand(many - 1, generator=generator)
        one = torch.nn.functional.one_hot(which, len(MORE)).float()
        out[k] = one[0]
        for a, o, to in zip(at, over, one[1:]):
            x = ((t - a) / o).clamp(0, 1)[:, None]
            out[k] += (to - out[k]) * x * x * (3 - 2 * x)
    return out.cuda()


class Lessons:
    def __init__(self, takes, singers, teacher, plain, mix, generator):
        self.takes = train.Takes(takes, singers)
        self.teacher, self.plain, self.mix, self.generator = teacher, plain, mix, generator
        self.ours = {s: torch.stack([self.shares(m["who"], singers) for m in OURS.values() if "who" in m and m["who"][0] == s]) for s in "fm"}

    @staticmethod
    def shares(who, singers):
        out = torch.zeros(len(singers))
        for part in who.split(","):
            name, _, share = part.partition(":")
            out[singers.index(name)] = float(share or 1)
        return out / out.sum()

    def draw(self, half):
        """Curves, places, vowels for the teacher and the pupil, and the target; the first `half` have the new vowels."""
        g = self.generator
        odds = (self.takes.long - train.LONG).clamp(min=0).float()
        which = torch.multinomial(odds, 2 * half, True, generator=g)
        start = (torch.rand(2 * half, generator=g) * odds[which]).long()
        _, (f0, level, bright, _, five, who) = self.takes.cut(which, start, train.LONG)
        who = who.clone()
        for k in range(2 * half):
            roll = float(torch.rand((), generator=g))
            sex = self.takes.takes[which[k]]["singer"][0]
            if roll < 0.35:
                who[k] = self.ours[sex][int(torch.randint(len(self.ours[sex]), (), generator=g))]
            elif roll < 0.5:  # between two of a sex
                other = [j for j, s in enumerate(self.takes.singers) if s[0] == sex]
                other = torch.nn.functional.one_hot(torch.tensor(other[int(torch.randint(len(other), (), generator=g))]), who.shape[1]).float().cuda()
                who[k] = 0.5 * who[k] + 0.5 * other
        new = path(half, train.LONG, g)
        five = torch.cat([new @ self.mix, five[half:]])
        pupil = torch.cat([torch.nn.functional.pad(new, (hybrid.VOWELS, 0)), torch.nn.functional.pad(five[half:], (0, len(MORE)))])
        voiced = torch.ones_like(f0)
        chance, stray = int(torch.randint(2**31, (), generator=g)), float(torch.rand((), generator=g) < 0.5)
        with torch.no_grad():
            tone, air, puffs = filters(self.teacher, (f0, level, bright, voiced, five), who, chance, stray)
            p = self.plain.net.numbers(self.plain.controls(f0[:half], level[:half], bright[:half], voiced[:half], five[:half]), f0[:half], level[:half], who[:half])
            gain = torch.ones_like(air.real)
            for k in range(half):
                own = {name: v[k] for name, v in p.items()} | {"f0": f0[k]}
                gain[k] = coloured(own, OURS["colour"], five[k])(tone[k : k + 1], None)[0]
        return (f0, level, bright, voiced, pupil), who, chance, stray, (tone * gain, air * gain, puffs)


def filters(voice, given, who, chance, stray):
    """A voice's filters, with the chance numbered `chance`: the same for every voice that is asked with it."""
    f0, level = given[:2]
    before = torch.cuda.get_rng_state()
    torch.cuda.manual_seed(chance)
    voice.stray = stray
    c = voice.controls(*given)
    torch.cuda.set_rng_state(before)
    return voice.net.filters(c, f0, level, who)


def apart(ours, real, f0, bands):
    """Nepers between two sets of filters, by ear's bands and frame; and what the phase and the beating of the breath add."""
    far = 0
    for a, b in zip(ours[:2], real[:2]):
        low = FLOOR * b.abs().amax(-1, keepdim=True)
        far = far + (torch.log(a.abs() + low) - torch.log(b.abs() + low)).abs() @ bands
    power = lambda x: (x.real.square() + x.imag.square()).sum(-1)
    turned = (power(ours[0] - real[0]) / power(real[0]).clamp(min=1e-18) + 1e-6).sqrt()  # the old half begins with no difference: a bare root has no slope there
    phase = torch.rand(len(f0), f0.shape[1] * HOP // 16, device=f0.device)
    return far.mean(), 0.3 * turned.mean() + 0.3 * (ours[2](phase) - real[2](phase)).abs().mean()


def main():
    ask = argparse.ArgumentParser()
    for name in ("material", "start", "plain", "out", "name"):
        ask.add_argument(name)
    ask.add_argument("seed", type=int)
    ask.add_argument("--ipa", default=HERE.parents[2] / "assets/data/sounds/ipa.toml")
    ask.add_argument("--trial", default=HERE.parent / "words/trial.toml")
    ask.add_argument("--steps", type=int, default=8000)
    ask.add_argument("--half", type=int, default=8)
    ask.add_argument("--rate", type=float, default=5e-4)
    ask.add_argument("--memory", type=float, default=4.0, help="GB at most")
    ask = ask.parse_args()
    torch.manual_seed(ask.seed)
    torch.cuda.set_per_process_memory_fraction(ask.memory / 16)  # the card is shared
    teacher, singers = load(ask.start)
    plain, same = load(ask.plain)
    assert same == singers, "the two voices' singers stand in another order"
    teacher.beyond = plain.beyond = None
    table = signs.Table(ask.ipa, ask.trial)
    mix = torch.tensor([table.shares(sign) for sign in MORE], dtype=torch.float32)
    state = torch.load(ask.start, map_location="cpu")
    said.MORE = MORE
    hybrid.CONTROLS = 4 + hybrid.VOWELS + len(MORE)
    pupil = hybrid.Voice(state["kind"], len(singers), *(state[k] for k in ("chance", "press", "still", "airy", "reach", "ceiling"))).cuda()
    pupil.load_state_dict(said.grown(state, (), table))
    pupil.guard, pupil.rest = True, teacher.rest
    takes = [t for part in sorted(glob.glob(ask.material + ".*")) for t in torch.load(part)]
    for t in takes:
        if t.get("scale") != "shared":
            t["level"] = t["level"] + hybrid.ZERO
    learn, check = ([t for t in takes if t["part"] == part] for part in ("train", "val"))
    lessons = Lessons(learn, singers, teacher, plain, mix.cuda(), torch.Generator().manual_seed(ask.seed))
    exam = Lessons(check, singers, teacher, plain, mix.cuda(), torch.Generator().manual_seed(0))
    del takes, learn, check
    bins = hybrid.SIZES["free"] // 2 + 1
    bands = measure.mel_bands(hybrid.SIZES["free"], 40, device="cuda")
    bands = bands if bands.shape[0] == bins else bands.T
    bands = bands / bands.sum(0).clamp(min=1e-9) / bands.shape[1]
    exam = [exam.draw(ask.half) for _ in range(12)]
    adam = torch.optim.AdamW(pupil.parameters(), ask.rate, (0.8, 0.99), weight_decay=1e-4)
    kept = {k: v.detach().clone() for k, v in pupil.state_dict().items()}
    out = pathlib.Path(ask.out)
    out.mkdir(parents=True, exist_ok=True)
    log = csv.writer(open(out / f"{ask.name}.csv", "w"))
    log.writerow(["step", "seconds", "new, dB", "old, dB"])
    begun = time.time()

    def judged(step):
        now = {k: v.clone() for k, v in pupil.state_dict().items()}
        pupil.load_state_dict(kept)
        far = [0.0, 0.0]
        with torch.no_grad():
            for given, who, chance, stray, real in exam:
                ours = filters(pupil, given, who, chance, stray)
                for part, cut in enumerate((slice(None, ask.half), slice(ask.half, None))):
                    a, b = ours[0][cut].abs(), real[0][cut].abs()
                    low = FLOOR * b.amax(-1, keepdim=True)
                    far[part] += float(((torch.log(a + low) - torch.log(b + low)).abs() @ bands).sum(-1).mean()) * 8.686 / len(exam)
        torch.save(state | {"net": {k: v.cpu() for k, v in kept.items()}, "step": step, "more": MORE, "validation": far[0]}, out / f"{ask.name}.pt")
        pupil.load_state_dict(now)
        row = [step, round(time.time() - begun)] + [round(x, 3) for x in far]
        log.writerow(row)
        print(*row, flush=True)

    judged(0)
    for step in range(1, ask.steps + 1):
        late = max(0.0, (step / ask.steps - 0.6) / 0.4)
        for group in adam.param_groups:
            group["lr"] = ask.rate * min(1, step / 200) * 0.03**late
        given, who, chance, stray, real = lessons.draw(ask.half)
        far, rest = apart(filters(pupil, given, who, chance, stray), real, given[0], bands.sum(1))
        loss = far + rest
        adam.zero_grad()
        loss.backward()
        assert torch.isfinite(torch.nn.utils.clip_grad_norm_(pupil.parameters(), 5.0)), f"step {step} is not finite"
        adam.step()
        with torch.no_grad():
            for k, v in pupil.state_dict().items():
                if v.is_floating_point():
                    kept[k].lerp_(v, 1 - min(0.999, step / (step + 100)))
        if step % 500 == 0 or step == ask.steps:
            judged(step)


if __name__ == "__main__":
    main()
