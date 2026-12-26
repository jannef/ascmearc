"""Which mixture of the five vowels each other vowel is, as trained singers sing it: real vowels of labelled songs, sung
again by the hybrid as the same singer on the same pitch and loudness, the mixture moved until it is nearest.

    vowels.py ALIGNED PLAIN.pt SHARED MATERIAL [--seed 1] [--ipa TABLE]

Fitted on half of the singers and judged on the other half, both ways round; then on all.
Distance: dB in 28 bands, the loudness of each piece taken out.
"""

import argparse
import csv
import json
import math
from pathlib import Path

import numpy as np
import soundfile
import torch

from touch import bands, load, mouth, signs, HOP, RATE  # which finds the singer and the curves

# The parts of a sung vowel that are heard as each sign: (from, to), as shares of its length.
PARTS = {"əʊ": (("əʊ", 0.15, 0.6), ("əʊ'", 0.88, 1.0)), "aʊ": (("aʊ", 0.15, 0.5), ("aʊ'", 0.88, 1.0)), "aɪ": (("aɪ", 0.15, 0.5), ("aɪ'", 0.88, 1.0))}
NOW = {"əʊ": "ə", "əʊ'": "ʊ̯", "aʊ": "a", "aʊ'": "ʊ̯", "aɪ": "a", "aɪ'": "ɪ̯"}


def pieces(ask):
    rows = {r["id"]: r for r in csv.DictReader(open(Path(ask.shared) / "split.csv"))}
    out = []
    for file in sorted(Path(ask.aligned).glob("f*.json")):
        d = json.loads(file.read_text())
        if d["use"] != "train":
            continue
        x, _ = soundfile.read(Path(ask.material) / rows[file.stem]["file"], always_2d=True)
        c = np.load(Path(ask.shared) / "curves" / f"{file.stem}.npz")
        at = np.arange(len(c["key"])) / 100
        known = np.isfinite(c["key"]) & (c["voiced"] > 0)
        for s in d["sounds"]:
            if not s["ipa"] or s["ipa"][0] not in "aɑɛeəiɪoɔuʊʌæɜ" or s["to"] - s["at"] < 0.15:
                continue
            for name, a, b in PARTS.get(s["ipa"], ((s["ipa"], 0.3, 0.75),)):
                a, b = (s["at"] + y * (s["to"] - s["at"]) for y in (a, b))
                b = min(max(b, a + 0.06), a + 0.4)
                count = int((b - a) * RATE / HOP)
                t = a + np.arange(count) * HOP / RATE
                if np.interp(t, at, known).mean() < 0.9:
                    continue
                out.append(dict(who=rows[file.stem]["singer"], name=name, sound=x.mean(1)[int(a * RATE) : int(a * RATE) + count * HOP].astype(np.float32),
                                **{n: np.interp(t, at[known], c[n][known]) for n in ("key", "level", "bright")}))
    return out


def main():
    ask = argparse.ArgumentParser()
    for name in ("aligned", "voice", "shared", "material"):
        ask.add_argument(name)
    ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--steps", type=int, default=250)
    ask.add_argument("--ipa", default=Path(__file__).resolve().parents[3] / "assets/data/sounds/ipa.toml")
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(2.0 / 16)
    torch.backends.cudnn.enabled = False  # its recurrent nets take no gradient while they judge
    voice, singers = load(ask.voice)
    table = signs.Table(ask.ipa)
    all_ = pieces(ask)
    names = sorted({p["name"] for p in all_})
    who = sorted({p["who"] for p in all_})
    now = torch.tensor([table.shares(NOW.get(n, n)) for n in names], dtype=torch.float32, device="cuda")
    tensor = lambda y: torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")

    def numbers(p, share):
        f0, level, bright = tensor(440 * 2 ** ((p["key"] - 69) / 12))[None], tensor(p["level"])[None], tensor(p["bright"])[None]
        one = torch.nn.functional.one_hot(torch.tensor([singers.index(p["who"])]), len(singers)).float().cuda()
        q = voice.net.numbers(voice.controls(f0, level, bright, torch.ones_like(f0), share.expand(1, f0.shape[1], 5)), f0, level, one)
        return {k: v[0] for k, v in q.items()}

    def off(some, shares, seed):
        q = [numbers(p, shares[names.index(p["name"])]) for p in some]
        q = {k: torch.cat([x[k] for x in q]) for k in q[0]}
        laid = signs.Laid([[0, len(q["f0"]) * HOP / RATE, 60]], end=math.inf)
        ours, real = bands(mouth.render(q, laid, 0.0, RATE, HOP, many=2, usual=-7.3, seed=seed)), bands(tensor(np.concatenate([p["sound"] for p in some])))
        out, k = [], 0
        for p in some:
            a, b = (x[k + 2 : k + len(p["key"]) - 2].mean(0) for x in (ours, real))
            k += len(p["key"])
            floor = b.max() - 50
            d = (a.maximum(floor + (a - b).detach().mean()) - b.maximum(floor))[:24]
            out.append((d - d.mean()).abs().mean())
        return torch.stack(out)

    def judge(some, shares):
        with torch.no_grad():
            return torch.cat([off(some[k : k + 16], shares, 5) for k in range(0, len(some), 16)]).cpu().numpy()

    def fit(some):
        torch.manual_seed(ask.seed)
        dice = np.random.default_rng(ask.seed)
        x = torch.nn.Parameter(torch.log(0.8 * now + 0.04))
        best = torch.optim.Adam([x], 0.05)
        by = {n: [p for p in some if p["name"] == n] for n in names}
        for _ in range(ask.steps):
            these = [by[n][dice.integers(len(by[n]))] for n in names if by[n]]
            loss = off(these, x.softmax(-1), int(dice.integers(1 << 30))).mean()
            best.zero_grad()
            loss.backward()
            best.step()
        return x.detach().softmax(-1)

    print(len(all_), "pieces of", " ".join(who))
    gains = {n: [] for n in names}
    halves = who[::2], who[1::2]
    for taught, asked in (halves, halves[::-1]):
        shares = fit([p for p in all_ if p["who"] in taught])
        some = [p for p in all_ if p["who"] in asked]
        for p, a, b in zip(some, judge(some, now), judge(some, shares)):
            gains[p["name"]].append((a, b))
    shares = fit(all_)
    print("sign  pieces  table's   fitted, on singers unseen;  the mixture of", " ".join(signs.VOWELS), "from all;  its first two formants, the table's")
    for k, n in enumerate(names):
        a, b = np.array(gains[n]).T
        some = [p for p in all_ if p["name"] == n]
        with torch.no_grad():
            f = [np.median(np.concatenate([numbers(p, s[k])["freq"][:, :2].cpu().numpy() for p in some]), 0).round().astype(int) for s in (shares, now)]
        print(f"{n:4} {len(a):4}  {a.mean():5.2f}  {b.mean():5.2f} (gain {np.mean(a - b):+.2f} +- {np.std(a - b) / math.sqrt(len(a)):.2f})  ", " ".join(f"{100 * x:3.0f}" for x in shares[k].tolist()), "  was", " ".join(f"{100 * x:3.0f}" for x in now[k].tolist()), "  ", *f[0], " was ", *f[1], flush=True)


if __name__ == "__main__":
    main()
