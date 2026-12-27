"""Step 2: from sounds the Rust singer made with known numbers, the copy finds the numbers again.

    python recover.py XTASK OUT_DIR

Six singers drawn at random each sing five vowels on eight pitches; the partials measured in those
sounds are all the search sees. 32 starts drawn at random, Adam down the gradient. Criterion, fixed
beforehand: the best start's partials within 0.5 dB (root mean square), and each number that the
sound pins down (below) within 5 % of its range.

A number is *loose* when it can move far while the partials hardly do, the others making up for it:
from the slopes at the true numbers, how far each may go (a share of its range) at half a dB.
"""
import json
import math
import pathlib
import random
import subprocess
import sys

import numpy as np
import soundfile
import torch

import singer
from check_copy import KEYS, RATE, ROWS, partials, patch

# Least, most, and whether by the logarithm.
SPACE = {
    "open": (0.3, 0.9, 0), "round": (-0.8, 1.5, 0), "tilt": (0.1, 24, 0), "ring": (-10, 16, 0),
    "top": (-60, -15, 0), "size": (0.8, 1.35, 1), "width": (0.6, 4, 1), "lowpass": (2000, 18000, 1),
    "highpass": (20, 400, 1), "dip1.freq": (500, 3000, 1), "dip1.gain": (-18, 6, 0),
    "dip1.q": (0.7, 6, 1), "dip2.freq": (3000, 7000, 1), "dip2.gain": (-18, 6, 0), "dip2.q": (0.7, 6, 1),
}
NAMES = list(SPACE)
SONGS = [(vowel, key) for vowel in list(ROWS) for key in KEYS]


def natural(unit):
    out = {}
    for k, (name, (a, b, log)) in enumerate(SPACE.items()):
        x = unit[..., k]
        out[name] = a * (b / a) ** x if log else a + (b - a) * x
    return out


def sung(unit, count=30):
    """dB of the partials [starts, songs, count] of singers [starts, numbers]."""
    x = {k: v[:, None] for k, v in natural(unit).items()}
    like = dict(dtype=unit.dtype, device=unit.device)
    rows = torch.tensor([ROWS[v] for v, _ in SONGS], **like)
    hertz = torch.tensor([440 * 2 ** ((k - 69) / 12) for _, k in SONGS], **like)
    freq = rows[..., 0] * x["size"][..., None]
    first = torch.maximum(freq[..., 0], 1.05 * hertz)
    second = torch.maximum(freq[..., 1], 1.25 * first)
    freq = torch.cat([first[..., None], second[..., None], freq[..., 2:], 1.45 * freq[..., 4:5]], -1)
    ring = torch.tensor([0, 0, 1, 1, 1], **like) * x["ring"][..., None]
    level = torch.cat([rows[..., 1] + ring, x["top"][..., None].expand(-1, len(SONGS), 1)], -1)
    width = torch.cat([rows[..., 2] * x["width"][..., None], 0.7 * freq[..., 5:]], -1)
    whole = lambda v: v.expand(-1, len(SONGS))
    dip = lambda k: torch.stack([whole(x[f"dip{k}.{f}"]) for f in ("freq", "gain", "q")], -1)
    p = {
        "f0": hertz[None].expand(unit.shape[0], -1), "gain": whole(x["open"]) * 0 - 10 * math.log10(2),
        "freq": freq, "level": level, "width": width, "dip": torch.stack([dip(1), dip(2)], -2),
    } | {k: whole(x[k]) for k in ("open", "round", "tilt", "lowpass", "highpass")}
    return 20 * torch.log10(singer.harmonics(p, count, RATE).abs() + 1e-7)


def main(xtask, out):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    rng = random.Random(7)
    torch.manual_seed(7)
    loose = []
    for _ in range(6):
        true = torch.tensor([rng.uniform(0.1, 0.9) for _ in NAMES], dtype=torch.float64)
        x = {k: float(v) for k, v in natural(true).items()}
        x["dips"] = [[x[f"dip{k}.{f}"] for f in ("freq", "gain", "q")] for k in (1, 2)]
        (out / "p.toml").write_text(patch(x))
        heard = torch.full((len(SONGS), 30), float("nan"))
        for k, (vowel, key) in enumerate(SONGS):
            (out / "s.toml").write_text(
                f'notes = [[0.0, {key}.0]]\nend = 0.7\nvowel = "{vowel}"\nsays = []\nloud = []\n')
            subprocess.run([xtask, "voice", "phrase", f"{out}/p.toml:x", f"{out}/s.toml", f"{out}/r.wav"], check=True)
            db = partials(soundfile.read(f"{out}/r.wav")[0], 440 * 2 ** ((key - 69) / 12), 0.4)
            heard[k, : len(db)] = torch.tensor(db)
        heard = heard.cuda()
        most = heard.nan_to_num(-200).amax(-1, keepdim=True)
        mask = (heard > most - 60).float()
        heard = heard.nan_to_num(0)
        off = lambda u: (((sung(u) - heard) ** 2 * mask).sum((1, 2)) / mask.sum()).sqrt()
        raw = torch.randn(32, len(NAMES), device="cuda", requires_grad=True)
        steps = 4000
        adam = torch.optim.Adam([raw], 0.05)
        plan = torch.optim.lr_scheduler.CosineAnnealingLR(adam, steps, 1e-4)
        for _ in range(steps):
            adam.zero_grad()
            off(torch.sigmoid(raw)).sum().backward()
            adam.step()
            plan.step()
        unit = torch.sigmoid(raw).detach()
        rms = off(unit).cpu()
        best = int(rms.argmin())
        # The slopes at the truth, and what half a dB leaves each number free to do.
        here = true.cuda().float()
        flat = lambda u: (sung(u[None])[0] * mask)[mask > 0]
        slope = torch.func.jacfwd(flat)(here).double()
        cover = torch.linalg.inv(slope.T @ slope / slope.shape[0] + 1e-9 * torch.eye(len(NAMES), device="cuda"))
        loose.append(0.5 * cover.diagonal().sqrt().cpu())
        miss = (unit[best].cpu().double() - true).abs()
        print(json.dumps({
            "best dB": round(float(rms[best]), 3), "median start dB": round(float(rms.median()), 3),
            "starts within 0.5 dB": int((rms < 0.5).sum()), "the truth's dB": round(float(off(here[None])), 3),
            "missed, share of range": {n: round(float(m), 3) for n, m in zip(NAMES, miss)},
        }), flush=True)
    print("free at 0.5 dB, share of range, median of the singers:")
    for f, n in sorted(zip(torch.stack(loose).median(0).values.tolist(), NAMES), reverse=True):
        print(f"  {n:<10} {f:.3f}")


if __name__ == "__main__":
    main(*sys.argv[1:])
