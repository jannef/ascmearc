"""Writes the weights and one song for the Rust trial, and what PyTorch makes of them, on the processor.

    python export.py CHECKPOINT SHARED OUT SUNG WHO [--fine]

With `--fine` the partials' sum is counted in 64 bits: PyTorch's own rounding taken away.
As `../singer/sing.py` sings SUNG by WHO, `--stray 0`. All chance is written down, so that the other side draws the same.
None of the files may enter the repository.
"""
import json
import pathlib
import struct
import sys

import numpy as np
import torch

sys.path.insert(0, str(pathlib.Path(__file__).parents[1] / "singer"))

# `sing.py` asks for the card by name; here everything stays on the processor.
for name in ("tensor", "zeros"):
    plain = getattr(torch, name)
    setattr(torch, name, lambda *a, plain=plain, device=None, **k: plain(*a, **k))
torch.Tensor.cuda = torch.nn.Module.cuda = lambda self: self
opened = torch.load
torch.load = lambda path: opened(path, map_location="cpu")

import csv

import hybrid
import sing

checkpoint, shared, out, name, whom = sys.argv[1:6]


def fine(f0, start):
    length = f0.shape[1] * hybrid.HOP
    f0 = hybrid.up(f0.double(), length)
    phase = (torch.cumsum(f0 / hybrid.RATE, 1) + start[:, None].double()) % 1.0
    count = (0.45 * hybrid.RATE / f0).floor()
    below = torch.sin(torch.pi * phase)
    comb = torch.sin((2 * count + 1) * torch.pi * phase) / (2 * below) - 0.5
    return phase.float(), torch.where(below.abs() < 1e-9, count, comb).float()


if "--fine" in sys.argv:
    hybrid.excite = fine
shared, out = pathlib.Path(shared), pathlib.Path(out)
out.mkdir(parents=True, exist_ok=True)
torch.set_num_threads(1)
voice, singers = sing.load(checkpoint)
voice.beyond = None  # the rule by pitch, which the Rust side does not have yet
voice.stray = 0.0

rows = {r["id"]: r for r in csv.DictReader(open(shared / "split.csv"))}
curves = dict(np.load(shared / "sung" / f"{name}.npz"))
score = json.loads((shared / "sung" / f"{name}.json").read_text())
ours = sing.OURS[whom]
given = sing.on_frames(curves, (score["vowel"], score.get("says", [])), len(curves["key"]) / 100)
voice.net.size = ours.get("size", 1.0)
voice.breath = ours.get("breath", 0.0)
level, bright = (float(x) for x in sing.usual(shared, rows, ours.get("usual", ours["who"]), score["vowel"]))
if "bright" in ours:
    bright = min(max(bright + ours["bright"], -18.2), -5.5)
given[1], given[2] = given[1] + level, given[2] + bright
hybrid.known(*given[:4])
who = sing.place(ours["who"], singers)

kept = {}
ask = voice.controls
voice.controls = lambda *a: kept.setdefault("controls", ask(*a))
voice.net.trunk.register_forward_hook(lambda m, i, o: kept.update(trunk=o))
draw = torch.randn
torch.randn = lambda *a, **k: kept.update(noise=draw(*a, **k)) or kept["noise"]
start = torch.tensor([0.37])
torch.manual_seed(1)
with torch.no_grad():
    y = voice(*given, who, start)[0]
    place = (who @ voice.net.trunk.who.weight)[0]


def raw(file, *tensors):
    for t in tensors:
        file.write(np.ascontiguousarray(t.detach().numpy(), "<f4").tobytes())


t = voice.net.trunk
with open(out / "weights.bin", "wb") as f:
    f.write(struct.pack("<4I", t.into.in_features, t.into.out_features, len(t.near), t.out.out_features))
    raw(f, t.into.weight, t.into.bias)
    for near, norm, mix in zip(t.near, t.norm, t.mix):
        raw(f, near.weight[:, 0], near.bias, norm.weight, norm.bias, mix[0].weight, mix[0].bias, mix[2].weight, mix[2].bias)
    raw(f, t.out.weight, t.out.bias)
frames = given[0].shape[1]
with open(out / f"{name}.song", "wb") as f:
    f.write(struct.pack("<I3f", frames, voice.net.size, voice.breath, float(start)))
    raw(f, place, *(g[0] for g in given[:4]), given[4][0], kept["controls"][0, :, hybrid.CONTROLS :], kept["noise"][0])
with open(out / f"{name}.torch", "wb") as f:
    raw(f, kept["trunk"][0], y)
print(name, frames, "frames; weights", sum(p.numel() for p in t.parameters()) - t.who.weight.numel(), "; loudest", float(y.abs().max()))
