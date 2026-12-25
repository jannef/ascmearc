"""The untrained Woglinde of `crates/ascmearc-synth/tests/singers.toml`, made to follow a real take's
pitch and loudness: what the curves alone are worth, without better numbers.

    python untrained.py SHARED OUT ID...
"""
import csv
import pathlib
import sys

import numpy as np
import soundfile
import torch

import material
import singer
from check_copy import APART, OVER, SPREAD, UPPER
from measure import RATE
from sing import SAID, on_frames

# The tenor's rows of `assets/data/sounds/vowels.toml`, which her patch sings with.
ROWS = {
    "ah": [[650, 0, 80], [1080, -6, 90], [2650, -7, 120], [2900, -8, 130], [3250, -22, 140]],
    "ooh": [[350, 0, 40], [600, -20, 60], [2700, -17, 100], [2900, -14, 120], [3300, -26, 120]],
    "oh": [[400, 0, 70], [800, -10, 80], [2600, -12, 100], [2800, -12, 130], [3000, -26, 135]],
    "eh": [[400, 0, 70], [1700, -14, 80], [2600, -12, 100], [3200, -14, 120], [3580, -20, 120]],
    "ee": [[290, 0, 40], [1870, -15, 90], [2800, -18, 100], [3250, -20, 120], [3540, -30, 120]],
}


def numbers(f0, vowel):
    rows = torch.tensor(ROWS[vowel], device=f0.device)[None].expand(len(f0), -1, -1).clone().float()
    freq = rows[..., 0] * 1.3
    # The mouth follows the note, not its vibrato.
    note = torch.nn.functional.avg_pool1d(torch.nn.functional.pad(f0[None], (30, 30), mode="replicate"), 61, 1)[0]
    freq[:, 0] = torch.maximum(freq[:, 0], OVER * 1.35 * note)
    freq[:, 1] = torch.maximum(freq[:, 1], APART * freq[:, 0])
    level = rows[..., 1] + torch.tensor([0, 0, 2, 2, 2], device=f0.device)
    top = UPPER * freq[:, 4:]
    whole = lambda x: torch.full_like(f0, x)
    return {
        "f0": f0, "gain": whole(0), "open": whole(0.6), "round": whole(0), "tilt": whole(0), "lowpass": whole(12000),
        "air": whole(-44), "air_centre": whole(3000), "puff": whole(0.9),
        "freq": torch.cat([freq, top], 1), "width": torch.cat([rows[..., 2] * 3, SPREAD * top], 1),
        "level": torch.cat([level, torch.full_like(top, -32)], 1),
    }


def main(shared, out, *names):
    shared = pathlib.Path(shared)
    rows = {r["id"]: r for r in csv.DictReader(open(shared / "split.csv"))}
    for name in names:
        curves = np.load(shared / "curves" / f"{name}.npz")
        vowel = dict(zip("aeiou", SAID))[rows[name]["vowel"]]
        f0, level, *_ = (x[0] for x in on_frames(curves, (vowel, []), len(curves["key"]) / 100))
        p = numbers(f0, vowel)
        with torch.no_grad():
            for _ in range(3):
                y = singer.render(p, RATE)
                p["gain"] = p["gain"] + (level - material.curves(y)[0][: len(level)]).clamp(-40, 40)
            y = singer.render(p, RATE)
        path = pathlib.Path(out) / rows[name]["file"]
        path.parent.mkdir(parents=True, exist_ok=True)
        soundfile.write(path, y.cpu().numpy(), RATE, subtype="FLOAT")


if __name__ == "__main__":
    main(*sys.argv[1:])
