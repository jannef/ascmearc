"""Step 3: how near today's singer can come to a real take when every number may follow it.

    python ceiling.py TAKE.wav FROM TO OUT_DIR NAME [KIND...]

The question is where the gap lies, so the same take is fitted four times:

- `still`: one setting for the whole take; only pitch and loudness move.
- `folds`: the pulse, its tilt, the low-pass and the breath also move, ten points a second; the mouth stands.
- `all slow`: the mouth moves too, all at ten points a second (a singer's articulation).
- `all fast`: everything at fifty points a second. This is the ceiling.

Beside them `partials`: the take's own measured partials and measured noise bands, summed as our
singer sums them. No singer that is a sum of partials and a filtered noise comes nearer.
"""
import json
import math
import pathlib
import sys

import soundfile
import torch

import measure
import singer
from measure import FRAMES_TRUE, HOP, RATE

# Least, most, by the logarithm, and whether it is of the mouth. The loader's bounds, or what `size`,
# `width` and `ring` can make of the vowels' rows.
SPACE = {
    "open": (0.3, 0.95, 0, 0), "round": (-1, 2, 0, 0), "tilt": (0.05, 36, 0, 0),
    "lowpass": (1000, 20000, 1, 0), "highpass": (20, 1000, 1, 1),
    "air": (-60, 0, 0, 0), "air_centre": (500, 12000, 1, 1), "air_q": (0.3, 3, 1, 1), "puff": (0, 1, 0, 1),
}
for k, (a, b, wide) in enumerate([
    (200, 1500, 500), (500, 3000, 800), (1700, 4200, 1000), (2500, 5500, 1000), (3500, 8000, 1000), (5000, 15000, 14000)
]):
    SPACE[f"freq{k}"], SPACE[f"width{k}"] = (a, b, 1, 1), (30 if k < 5 else 500, wide, 1, 1)
    if k:
        SPACE[f"level{k}"] = (-80, 12, 0, 1)
for k in range(3):
    SPACE |= {f"dip{k}.freq": (200, 12000, 1, 1), f"dip{k}.gain": (-24, 12, 0, 1), f"dip{k}.q": (0.5, 8, 1, 1)}
NAMES = list(SPACE)
START = {"open": 0.6, "round": 0.3, "tilt": 4, "lowpass": 10000, "highpass": 40, "air": -35, "air_centre": 3000,
         "air_q": 0.5, "puff": 0.6, "freq0": 700, "freq1": 1250, "freq2": 2900, "freq3": 3900, "freq4": 5000,
         "freq5": 8000, "width0": 150, "width1": 200, "width2": 300, "width3": 300, "width4": 400, "width5": 5000,
         "level1": -6, "level2": -15, "level3": -18, "level4": -25, "level5": -35,
         "dip0.freq": 1800, "dip1.freq": 4500, "dip2.freq": 7000,
         "dip0.gain": -1, "dip1.gain": -1, "dip2.gain": -1, "dip0.q": 2, "dip1.q": 2, "dip2.q": 2}


def raw(name, value, space=SPACE):
    a, b, log, _ = space[name]
    x = math.log(value / a) / math.log(b / a) if log else (value - a) / (b - a)
    return math.log(x / (1 - x))


def knots(x, count):
    """[points, k] drawn straight over `count` frames."""
    if x.shape[0] == 1:
        return x.expand(count, -1)
    return torch.nn.functional.interpolate(x.T[None], count, mode="linear", align_corners=True)[0].T


def numbers(parts, f0):
    x = torch.sigmoid(torch.cat([knots(p, len(f0)) for p in parts["at"]], -1))
    out = {}
    for name, u in zip(parts["names"], x.unbind(-1)):
        a, b, log, _ = SPACE[name]
        out[name] = a * (b / a) ** u if log else a + (b - a) * u
    stack = lambda of: torch.stack(of, -1)
    p = {k: out[k] for k in ("open", "round", "tilt", "lowpass", "highpass", "air", "air_centre", "puff")}
    p["air_q"] = out["air_q"][:, None]
    p["f0"], p["gain"] = f0, knots(parts["gain"], len(f0))[:, 0]
    p["freq"] = stack([out[f"freq{k}"] for k in range(6)])
    p["width"] = stack([out[f"width{k}"] for k in range(6)])
    p["level"] = stack([out["open"] * 0] + [out[f"level{k}"] for k in range(1, 6)])
    p["dip"] = torch.stack([stack([out[f"dip{k}.{f}"] for f in ("freq", "gain", "q")]) for k in range(3)], -2)
    return p


BINS = 257


def noise_bands(p, share):
    """dB of the breath's mel bands as `measure.bands` gives them."""
    freq = torch.linspace(0, RATE / 2, BINS, device=share.device)[None].clamp(min=20)
    gain = (singer.breath(freq, p, RATE) * singer.mouth(freq, p, RATE)).abs() ** 2
    x = torch.linspace(0, 1, 64, device=share.device)[None]
    puff = singer.puffs(x, p["open"][:, None], p["puff"][:, None]).square().mean(-1, keepdim=True)
    power = gain * puff * 10 ** (p["gain"][:, None] / 10) * 0.5 * RATE / 48000
    return 10 * torch.log10(power @ share + 1e-12)


def fit(c, f0, noise, kind, seed, steps=1500):
    """The numbers nearest to the partials `c` and the noise's bands."""
    count = len(f0)
    seconds = count / FRAMES_TRUE
    slow, fast = max(2, round(10 * seconds)), max(2, round(50 * seconds))
    rate = {"still": (1, 1), "folds": (slow, 1), "all slow": (slow, slow), "all fast": (fast, fast)}[kind]
    torch.manual_seed(seed)
    names, at = [], []
    for mouth in (0, 1):
        own = [n for n in NAMES if SPACE[n][3] == mouth]
        names += own
        start = torch.tensor([raw(n, START[n]) for n in own], device=f0.device)
        at.append((start + 0.5 * torch.randn_like(start) * (seed > 0)).expand(rate[mouth], -1).clone().requires_grad_())
    want = 20 * torch.log10(c.abs() + 1e-6)
    gain = torch.full((fast, 1), float(want.amax(-1).median()) + 6, device=f0.device, requires_grad=True)
    parts = {"names": names, "at": at, "gain": gain}
    # What is heard: all within 60 dB of the loudest partial of the take, the more the louder.
    weight = ((want - want.max() + 65) / 40).clamp(0, 1)
    share = measure.mel_bands(2 * (BINS - 1), 40, device=f0.device)
    audible = ((noise - want.max() + 75) / 40).clamp(0, 1)
    adam = torch.optim.Adam([{"params": at, "lr": 0.03}, {"params": [gain], "lr": 0.2}])
    plan = torch.optim.lr_scheduler.CosineAnnealingLR(adam, steps, 1e-4)
    huge = lambda d: torch.nn.functional.huber_loss(d, d * 0, reduction="none", delta=6.0)
    for step in range(steps):
        adam.zero_grad()
        p = numbers(parts, f0)
        ours = 20 * torch.log10(singer.harmonics(p, c.shape[-1], RATE).abs() + 1e-6)
        loss = (huge(ours - want) * weight).sum() / weight.sum()
        loss = loss + 0.3 * (huge(noise_bands(p, share) - noise) * audible).sum() / audible.sum()
        for x in at:
            if x.shape[0] > 1:
                loss = loss + 0.02 * (x[1:] - x[:-1]).square().sum(-1).mean()
        loss.backward()
        adam.step()
        plan.step()
    return {k: v.detach() for k, v in numbers(parts, f0).items()}, float(loss)


def distance(ours, real):
    """How far two sounds of one length are: dB between mel bands, by band and all together, and the
    usual multi-resolution spectral distance (its log and its linear part)."""
    n = min(len(ours), len(real))
    ours, real = ours[:n], real[:n]
    a, b = measure.bands(ours), measure.bands(real)
    heard = b > b.max() - 60
    edges = 700 * (torch.exp(torch.linspace(math.log(1 + 60 / 700), math.log(1 + 16000 / 700), 42)) - 1)
    out = {}
    for low, high in ((60, 1000), (1000, 2500), (2500, 5000), (5000, 9000), (9000, 16000), (60, 16000)):
        inside = ((edges[1:-1] >= low) & (edges[1:-1] < high)).to(b.device) & heard
        out[f"{low}-{high}"] = round(float((a - b)[inside].abs().mean()), 2) if inside.any() else None
    logs = lines = 0
    for size in (256, 512, 1024, 2048, 4096):
        window = torch.hann_window(size, device=real.device)
        s = [torch.stft(x, size, size // 4, window=window, return_complex=True).abs() for x in (ours, real)]
        floor = s[1].max() * 1e-4
        logs += float((torch.log(s[0] + floor) - torch.log(s[1] + floor)).abs().mean()) / 5
        lines += float((s[0] - s[1]).norm() / s[1].norm()) / 5
    return out | {"log spectrum": round(logs, 3), "linear spectrum": round(lines, 3)}


def oracle(c, f0, noise, generator):
    """The measured partials and a noise with the measured bands."""
    count = noise.shape[-1]
    share = measure.mel_bands(1024, count, device=f0.device)
    wide = share.sum(0)
    power = 10 ** (noise / 10) / wide
    gain = (power @ (share / share.sum(-1, keepdim=True).clamp(min=1e-3)).T / (0.5 * RATE / 48000)).sqrt()
    tone = singer.sum_harmonics(c, singer.turns(f0, RATE), HOP)
    white = singer.white(len(tone), RATE, f0.device, generator)
    return tone + singer.filtered(white, gain[: len(f0)], HOP)


def main(take, start, end, out, name, *kinds):
    torch.cuda.set_per_process_memory_fraction(0.12)
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    x, rate = soundfile.read(take)
    assert rate == RATE
    x = torch.tensor(x[int(float(start) * RATE) : int(float(end) * RATE)], dtype=torch.float32, device="cuda")
    f0, unlike = measure.yin(x)
    f0 = measure.refine(x, f0)
    count = int(16000 / float(f0.median()))
    c, tone, rest = measure.split(x, f0, count)
    noise = measure.bands(rest)[: len(f0)]
    noise = torch.nn.functional.pad(noise.T, (0, len(f0) - len(noise)), mode="replicate").T
    print(f"{len(x) / RATE:.2f} s, pitch {float(f0.min()):.0f}-{float(f0.max()):.0f} Hz, {count} partials, "
          f"noise {10 * math.log10(float(rest.square().sum() / x.square().sum())):.1f} dB under the whole")
    save = lambda label, y: soundfile.write(out / f"{name}_{label}.wav", y.cpu().numpy(), RATE, subtype="FLOAT")
    save("real", x)
    generator = torch.Generator("cuda").manual_seed(1)
    result = {}
    y = oracle(c, f0, noise, generator)
    result["partials"] = distance(y, x)
    save("partials", y)
    print("partials", json.dumps(result["partials"]), flush=True)
    for kind in kinds or ("still", "folds", "all slow", "all fast"):
        best = None
        for seed in range(2):
            p, loss = fit(c, f0, noise, kind, seed)
            if best is None or loss < best[1]:
                best = (p, loss)
            print(f"   {kind} seed {seed}: {loss:.3f}", flush=True)
        p = best[0]
        with torch.no_grad():
            y = singer.render(p, RATE, count)
            miss = 20 * torch.log10(singer.harmonics(p, count, RATE).abs() + 1e-6) - 20 * torch.log10(c.abs() + 1e-6)
        want = 20 * torch.log10(c.abs() + 1e-6)
        heard = want > want.max() - 50
        result[kind] = distance(y, x) | {"partials' rms dB": round(float(miss[heard].square().mean().sqrt()), 2)}
        print(kind, json.dumps(result[kind]), flush=True)
        save(kind.replace(" ", "_"), y)
        torch.save({k: v.cpu() for k, v in p.items()}, out / f"{name}_{kind.replace(' ', '_')}.pt")
    torch.save({"c": c.cpu(), "f0": f0.cpu(), "noise": noise.cpu()}, out / f"{name}_measured.pt")
    (out / f"{name}.json").write_text(json.dumps(result, indent=1))


if __name__ == "__main__":
    main(*sys.argv[1:])
