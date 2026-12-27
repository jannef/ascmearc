"""The voice's `free` network on an instrument: its lessons, and takes played by it. Needs ../singer and its Python; a graphics card.

    voice.py material SHARED LIST OUT.pt INSTRUMENT       lessons for ../singer/train.py (reads split.csv's part; LIST's `teach` column, if
                                                          there, goes over it)
    voice.py rest CHECKPOINT OUT.pt ID...                 the standing noises that suit these learned takes best, written beside the weights; with
                                                          FOR=-cello one instrument's own, as CHECKPOINT-rest-cello.pt
    voice.py play CHECKPOINT OUT.pt FOLDER [--as PLAYER] [--draw N] [--curves DRAWN] ID...     FOLDER/ID.npy, each a whole take by its own curves,
                                                          or by the performer's, DRAWN/ID.curves.npz of `perform.py`

Loudness: one gain a player brings the middle of its takes to USUAL, where the network's fixed numbers expect a voice.
"""

import argparse
import csv
import glob
import os
import sys
from pathlib import Path

import numpy as np
import torch

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parent.parent / "singer")]
import small  # noqa: E402
import hybrid  # noqa: E402
import material  # noqa: E402
import measure  # noqa: E402
from measure import HOP, RATE  # noqa: E402

USUAL = 22.0  # dB, the voices' own middle


def lessons(shared, listing, out, instrument):
    rows = [r for r in csv.DictReader(open(shared / "split.csv")) if r["section"] == instrument]
    over = {r["id"]: r.get("teach") for r in csv.DictReader(open(listing))}
    takes = []
    for row in rows:
        x = torch.tensor(np.load(shared / "sound" / f"{row['id']}.npy").astype(np.float32)).cuda()
        key = np.load(shared / "curves" / f"{row['id']}.npz")["key"].astype(float)
        known = np.isfinite(key)
        count = len(x) // HOP
        x = x[: count * HOP]
        at = np.arange(count) * HOP / RATE * 100
        way = np.interp(at, np.flatnonzero(known), key[known])
        rough = torch.tensor(440 * 2 ** ((way - 69) / 12), dtype=torch.float32, device="cuda")
        f0 = measure.refine(x, rough, rounds=3)[:count]
        far = (12 * torch.log2(f0 / rough)).abs()
        f0 = torch.where(torch.isfinite(far) & (far < 0.6), f0, rough)
        voiced = np.interp(at, np.arange(len(key)), known.astype(float)) > 0.5
        level, bright = material.curves(x, f0)
        takes.append({"id": row["id"], "singer": row["singer"], "vowel": "a", "manner": row["manner"], "group": row["group"], "part": over.get(row["id"]) or row["part"],
                      "x": x.cpu(), "f0": f0.cpu(), "unlike": torch.tensor(np.where(voiced, 0.0, 1.0), dtype=torch.float32), "level": level[:count].cpu(), "bright": bright[:count].cpu(), "scale": "shared"})
        print(row["id"], takes[-1]["part"], f"{count / 200:.0f} s, refined pitch off by {float(far[torch.tensor(voiced).cuda()].median()) * 100:.1f} cents, set back in {float((far >= 0.6).float().mean()):.1%}", flush=True)
    for player in sorted({t["singer"] for t in takes}):
        own = [t for t in takes if t["singer"] == player]
        heard = torch.cat([t["level"][t["unlike"] < 0.5] for t in own])
        gain = USUAL - float(heard[heard > heard.max() - 40].median())
        peak = max(float(t["x"].abs().max()) for t in own) * 10 ** (gain / 20)
        if peak > 1:
            print(player, f"would clip by {20 * np.log10(peak):.1f} dB: so much softer")
            gain -= 20 * np.log10(peak)
        for t in own:
            t["sound"] = (t.pop("x") * 10 ** (gain / 20) * 32767).round().clamp(-32768, 32767).to(torch.int16)
            # Under the first gain the sum has a floor of 1e-9; far below all that sounds.
            t["level"] = t["level"] + gain
        print(player, f"gain {gain:.1f} dB")
    torch.save(takes, f"{out}.0")
    print({p: round(sum(len(t["sound"]) for t in takes if t["part"] == p) / RATE / 60, 1) for p in ("train", "val", "test")}, "minutes")


def everything(material):
    """The takes of all of a material's parts, each once."""
    return list({t["id"]: t for part in sorted(glob.glob(f"{material}.*")) for t in torch.load(part)}.values())


def middle(takes):
    of = lambda name: float(torch.cat([t[name][(t["unlike"] < 0.5) & (t["level"] > t["level"].max() - 25)] for t in takes]).median())
    return of("level"), of("bright")


def given(take, singers, player=None, takes=()):
    """The network's inputs for a whole take."""
    level, bright = take["level"].clone(), take["bright"].clone()
    if player:
        there, here = middle([t for t in takes if t["singer"] == player]), middle([take])
        level, bright = level + there[0] - here[0], bright + there[1] - here[1]
    shares = torch.zeros(len(level), hybrid.VOWELS)
    shares[:, 0] = 1
    who = torch.zeros(1, len(singers))
    who[0, singers.index(player or take["singer"])] = 1
    return [v.float().cuda()[None] for v in (take["f0"], level, bright, take["unlike"] < 0.25, shares)] + [who.cuda()]


def drawn(take, folder):
    """The take with the performer's curves (100 a second, less their middle) in its own ones' place."""
    x = np.load(Path(folder) / f"{take['id']}.curves.npz")["x"]
    at = np.arange(len(take["f0"])) * HOP / RATE * 100
    key, level, bright = (torch.tensor(np.interp(at, np.arange(len(x)), c), dtype=torch.float32) for c in x.T)
    return take | {"f0": 440 * 2 ** ((key - 69) / 12), "level": level, "bright": bright, "unlike": (level < -29).float()}


def load(checkpoint):
    state = torch.load(checkpoint)
    small.sized(len(state["net"]["net.trunk.into.bias"]))
    voice = hybrid.Voice(state["kind"], len(state["singers"]), state["chance"], state["press"], state["still"], state["airy"], state["reach"], state["ceiling"]).cuda().eval()
    voice.load_state_dict(state["net"])
    voice.guard, voice.stray, voice.speed = True, 0.0, state.get("speed", 0.0)  # its moving chance as slow as it learned it
    voice.rest = state["rest"].cuda() if "rest" in state else 0.0
    return voice, state["singers"], state


@torch.no_grad()
def play(voice, inputs, draw):
    torch.manual_seed(draw)
    return voice(*inputs)[0]


def rest(checkpoint, takes, ids):
    """The set with the least (miss of the bands, dB) + (the noise between the partials' miss, dB) / 2, as for the voice."""
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
    voice, singers, state = load(checkpoint)
    learned = [t for t in takes if t["id"] in ids]
    dice = torch.Generator().manual_seed(11)
    sets = torch.cat([torch.zeros(1, voice.still), torch.randn(48, voice.still, generator=dice).clamp(-2, 2)])
    asked = [given(t, singers) for t in learned]
    real = [parts(t["sound"].cuda().float() / 32767, a[0][0], a[3][0]) for t, a in zip(learned, asked)]
    score = []
    for one in sets:
        voice.rest = one.cuda()
        off = [(parts(play(voice, a, 1), a[0][0], a[3][0]) - r) for a, r in zip(asked, real)]
        off = torch.stack(off).nanmedian(0).values.abs()
        score.append(float(off[:20].mean() + off[20:].mean() / 2))
    best = int(np.argmin(score))
    print(f"set {best}: {score[best]:.2f}, the zero one {score[0]:.2f}, the middle one {np.median(score):.2f}")
    torch.save(state | {"rest": sets[best]}, str(checkpoint).replace(".pt", f"-rest{os.environ.get('FOR', '')}.pt"))


def parts(x, f0, voiced):
    """20 bands' mean strengths against the whole, and the strength between the partials against them in three bands; dB."""
    size = 4096
    n = len(x) // HOP
    window = torch.hann_window(size, device=x.device)
    frames = measure.frames(x, size)[:n:4] * window
    power = torch.fft.rfft(frames).abs() ** 2
    hertz = torch.arange(size // 2 + 1, device=x.device) * RATE / size
    f0, on = f0[:n:4], (voiced[:n:4] > 0.5)
    m = min(len(f0), len(power))
    power, f0, on = power[:m], f0[:m], on[:m]
    steady = torch.zeros(m, dtype=torch.bool, device=x.device)
    steady[2:-2] = ((torch.log2(f0[4:] / f0[:-4])).abs() < 0.03) & on[2:-2]
    edge = torch.logspace(np.log10(150), np.log10(12000), 21).tolist()
    whole = torch.stack([power[on][:, (hertz >= a) & (hertz < b)].sum(-1).mean() for a, b in zip(edge, edge[1:])])
    turn = (hertz[None] / f0[:, None]) % 1
    gap, near = (turn > 0.3) & (turn < 0.7), (turn < 0.15) | (turn > 0.85)
    noise = []
    for a, b in ((200, 1200), (1200, 3000), (3000, 6000)):
        where = ((hertz >= a) & (hertz < b))[None] & steady[:, None]
        noise.append(10 * torch.log10((power * (gap & where)).sum() / (power * (near & where)).sum()))
    return torch.cat([10 * torch.log10(whole / whole.sum() + 1e-9), torch.stack(noise)])


def main():
    if sys.argv[1] == "material":
        return lessons(Path(sys.argv[2]), sys.argv[3], *sys.argv[4:6])
    ask = argparse.ArgumentParser()
    for name in ("what", "checkpoint", "material"):
        ask.add_argument(name)
    ask.add_argument("--as", dest="player")
    ask.add_argument("--draw", type=int, default=1)
    ask.add_argument("--curves")
    ask.add_argument("rest", nargs="+")
    ask = ask.parse_args()
    takes = everything(ask.material)
    if ask.what == "rest":
        return rest(ask.checkpoint, takes, ask.rest)
    folder, *ids = ask.rest
    Path(folder).mkdir(parents=True, exist_ok=True)
    voice, singers, _ = load(ask.checkpoint)
    for t in (t for t in takes if t["id"] in ids):
        player = ask.player
        if ask.curves:
            t, player = drawn(t, ask.curves), player or t["singer"]
        inputs = given(t, singers, player, [u for u in takes if u["part"] == "train"])
        y = play(voice, inputs, ask.draw)
        level = material.curves(y)[0][: inputs[1].shape[1]]
        asked = torch.nn.functional.max_pool1d(inputs[1][:, None], 21, 1, 10)[0, 0][: len(level)]
        print(t["id"], f"the loudest frame {float((level - asked).max()):.1f} dB over the asked", flush=True)
        np.save(Path(folder) / f"{t['id']}.npy", y.cpu().numpy())


if __name__ == "__main__":
    torch.cuda.set_per_process_memory_fraction(0.24)
    main()
