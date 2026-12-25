"""Whether consonants can be learned beyond the rules: real passages from vowel to vowel, sung again by the hybrid on
the singer's own pitch and loudness with the rules' consonants, and corrected by a constant for each sound (`each`) or
by a small net that also knows where in the consonant it is, the pitch, the vowels, and the neighbours (`net`).

    touch.py cut ALIGNED ALIGNED_TOO SHARED MATERIAL OUT.pt [--who f]
    touch.py teach CUT.pt PLAIN.pt SHARED OUT.pt --kind each|net --without caro|dona|row|none --seed 1

Distance: dB in 28 bands, 200 times a second, from 100 ms before the consonants to 100 ms after, on a song not taught.
"""

import argparse
import csv
import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "singer"), str(HERE.parent / "curves")]

import numpy as np
import soundfile
import torch

import hybrid
import mouth
import signs
from measure import HOP, RATE
from sing import load

VOWEL = "aɑɛeəiɪoɔuʊʌæɜ"
SIDE = 0.35  # seconds of vowel either side
SPLIT = {"tʃ": ("t", "ʃ", 0.5)}
TWO = {"aɪ": ("a", "ɪ"), "aʊ": ("a", "ʊ"), "əʊ": ("ə", "ʊ")}


def cut(ask):
    table = signs.Table(ask.ipa)
    rows = {r["id"]: r for r in csv.DictReader(open(Path(ask.shared) / "split.csv"))}
    out = []
    for file in sorted(Path(ask.one).glob(f"{ask.who}*.json")):
        a, b = (json.loads((Path(d) / file.name).read_text()) for d in (ask.one, ask.two))
        a_, b_ = ([s for s in x["sounds"] if s["ipa"]] for x in (a, b))
        if a["use"] != "train" or [s["ipa"] for s in a_] != [s["ipa"] for s in b_]:
            continue
        sure = [abs(s["at"] - o["at"]) < 0.04 and abs(s["to"] - o["to"]) < 0.04 for s, o in zip(a_, b_)]
        x, rate = soundfile.read(Path(ask.material) / rows[file.stem]["file"], always_2d=True)
        assert rate == RATE
        x = x.mean(1)
        c = np.load(Path(ask.shared) / "curves" / f"{file.stem}.npz")
        full = [k for k, s in enumerate(a_) if s["ipa"][0] in VOWEL]
        for i, j in zip(full, full[1:]):
            run = a_[i : j + 1]
            if j == i + 1 or not all(sure[i : j + 1]) or any(abs(p["to"] - q["at"]) > 0.03 for p, q in zip(run, run[1:])):
                continue
            if any(s["ipa"] not in table.signs and s["ipa"] not in SPLIT for s in run[1:-1]) or min(run[0]["to"] - run[0]["at"], run[-1]["to"] - run[-1]["at"]) < 0.12:
                continue
            start, end = run[1]["at"], run[-1]["at"]
            begin, count = start - SIDE, int(round((end - start + 2 * SIDE) * RATE / HOP))
            if begin < 0 or (begin + count * HOP / RATE) * RATE > len(x):
                continue
            t = begin + np.arange(count) * HOP / RATE
            at = np.arange(len(c["key"])) / 100
            known = np.isfinite(c["key"]) & (c["voiced"] > 0)
            # The voice runs on under the consonants as the vowels beside have it.
            vowel = (at < start - 0.05) & (at > start - SIDE) | (at > end + 0.06) & (at < end + SIDE)
            if (known & vowel).sum() < 20 or (known & vowel & (at < start)).sum() < 6 or (known & vowel & (at > end)).sum() < 6:
                continue
            key = np.interp(t, at[known], c["key"][known])
            level, bright = (np.interp(t, at[known & vowel], c[n][known & vowel]) for n in ("level", "bright"))
            level = level - 25.84  # as `words.py`'s COUNTED
            held = []
            for s in run[1:-1]:
                parts = [(s["ipa"], s["at"], s["to"])]
                if s["ipa"] in SPLIT:
                    p, q, share = SPLIT[s["ipa"]]
                    mid = s["at"] + share * (s["to"] - s["at"])
                    parts = [(p, s["at"], mid), (q, mid, s["to"])]
                held += [(p, u - begin, v - begin) for p, u, v in parts]
            first, last = (TWO.get(s["ipa"], (s["ipa"],) * 2) for s in (run[0], run[-1]))
            sound = x[int(begin * RATE) : int(begin * RATE) + count * HOP]
            out.append({"who": rows[file.stem]["singer"], "song": next(w for w in ("caro", "dona", "row") if w in file.stem),
                        "key": key, "level": level, "bright": bright, "held": held, "from": table.shares(first[1]), "to": table.shares(last[0]), "sound": sound.astype(np.float32)})
    print(len(out), "passages,", round(sum(len(o["sound"]) for o in out) / RATE), "seconds")
    torch.save(out, ask.out)


def joined(cuts, table):
    """Several passages one after another: their curves, their consonants, and which frames count."""
    held, now, shares, count = [], 0.0, [], []
    for c in cuts:
        long = len(c["key"]) * HOP / RATE
        t = np.arange(len(c["key"])) * HOP / RATE
        start, end = c["held"][0][1], c["held"][-1][2]
        x = np.clip((t - start) / (end - start), 0, 1)[:, None]
        shares.append(np.array(c["from"]) + (np.array(c["to"]) - np.array(c["from"])) * x * x * (3 - 2 * x))
        for p, a, b in c["held"]:
            row = table.signs[p]
            held.append(signs.Sound(p, now + a, now + b, (b - a) / row["hold"], row["consonant"]))
        count.append((t > start - 0.1) & (t < end + 0.1))
        now += long
    laid = signs.Laid([[0, now, 60]], held=held, end=math.inf)
    join = lambda n: np.concatenate([c[n] for c in cuts])
    return laid, join("key"), join("level"), join("bright"), np.concatenate(shares), np.concatenate(count), join("sound")


class Touch(torch.nn.Module):
    """Corrections: log2 of five formants, dB of five, dB of the hiss, dB of the tilt, share of the opening."""

    MOST = torch.tensor([0.5] * 5 + [18.0] * 5 + [12.0, 8.0, 0.15])

    def __init__(self, kind, names):
        super().__init__()
        self.kind, self.names = kind, names
        n, out = len(names), len(self.MOST)
        if kind == "each":
            self.row = torch.nn.Parameter(torch.zeros(n, out))
        else:
            # This sound and its neighbours, how far into it and to its end, its length, pitch, and mouth.
            self.net = torch.nn.Sequential(torch.nn.Linear(3 * n + 11, 64), torch.nn.GELU(), torch.nn.Dropout(0.1), torch.nn.Linear(64, 64), torch.nn.GELU(), torch.nn.Linear(64, out))
            torch.nn.init.zeros_(self.net[-1].weight)
            torch.nn.init.zeros_(self.net[-1].bias)

    def forward(self, held):
        def move(q, t):
            total = torch.zeros(len(t), len(self.MOST), device=t.device)
            for k, h in enumerate(held):
                near = mouth.near(h, t, h.row["into"], h.row["out"], -10.0)
                here = torch.nonzero(near > 0)[:, 0]
                number = self.names.index(h.ipa)
                if self.kind == "each":
                    x = self.row[number].expand(len(here), -1)
                else:
                    one = torch.zeros(3 * len(self.names), device=t.device)
                    one[number] = 1
                    for j, side in ((k - 1, 1), (k + 1, 2)):
                        if 0 <= j < len(held) and min(abs(held[j].to - h.at), abs(held[j].at - h.to)) < 0.01:
                            one[side * len(self.names) + self.names.index(held[j].ipa)] = 1
                    s = t[here]
                    place = torch.stack([(s - h.at) / 0.1, (h.to - s) / 0.1, ((s - h.at) / (h.to - h.at)).clamp(-1, 2), 0 * s + math.log(h.to - h.at) + 2.3, torch.log2(q["f0"][here] / 440),
                                         q["tilt"][here] / 20 - 1], -1)
                    mouth_ = torch.log2(q["freq"][here][:, :5] / torch.tensor([600.0, 1500, 2700, 3700, 5000], device=t.device))
                    x = self.net(torch.cat([one.expand(len(here), -1), place, mouth_], -1))
                total = total.index_add(0, here, near[here][:, None] * torch.tanh(x) * self.MOST.to(t.device))
            q = dict(q, freq=torch.cat([q["freq"][:, :5] * 2 ** total[:, :5], q["freq"][:, 5:]], -1), level=torch.cat([q["level"][:, :5] + total[:, 5:10], q["level"][:, 5:]], -1),
                     tilt=(q["tilt"] + total[:, 11]).clamp(0.05, 40), open=(q["open"] + total[:, 12]).clamp(0.3, 0.95))
            return q, total[:, 10]

        return move


def bands(x):
    """[frames, 28] dB, a frame every HOP samples; the powers of three frames together, since a hiss is chance."""
    n = 512
    s = torch.stft(x[None], n, HOP, window=torch.hann_window(n, device=x.device), return_complex=True)[0].abs() ** 2
    mel = lambda f: 2595 * math.log10(1 + f / 700)
    edges = 700 * (10 ** (np.linspace(mel(80), mel(14000), 30) / 2595) - 1)
    hertz = np.fft.rfftfreq(n, 1 / RATE)
    bank = np.stack([np.interp(hertz, [a, max(b, a + 90), max(c, a + 180)], [0, 1, 0]) for a, b, c in zip(edges, edges[1:], edges[2:])])
    power = torch.nn.functional.avg_pool1d((torch.tensor(bank, dtype=torch.float32, device=x.device) @ s)[None], 3, 1, 1)[0]
    return 10 * torch.log10(power.T + 1e-7)


class Work:
    def __init__(self, voice, table):
        self.voice, self.singers = load(voice)
        self.table = table
        self.short = 1.0

    def distance(self, cuts, touch, seed):
        laid, key, level, bright, shares, count, real = joined(cuts, self.table)
        tensor = lambda y: torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")
        who = torch.zeros(len(key), len(self.singers), device="cuda")
        now, f0 = 0, tensor(440 * 2 ** ((key - 69) / 12))
        p = []
        with torch.no_grad():
            for c in cuts:
                s = slice(now, now + len(c["key"]))
                now = s.stop
                one = torch.nn.functional.one_hot(torch.tensor([self.singers.index(c["who"])]), len(self.singers)).float().cuda()
                p.append({k: v[0] for k, v in self.voice.net.numbers(hybrid.controls(f0[s][None], tensor(level[s])[None], tensor(bright[s])[None], torch.ones_like(f0[s])[None], tensor(shares[s])[None]), f0[s][None], tensor(level[s])[None], one).items()})
        p = {k: torch.cat([x[k] for x in p]) for k in p[0]}
        ours = mouth.render(p, laid, 0.0, RATE, HOP, many=2, short=self.short, usual=-7.3, seed=seed, touch=touch(laid.held) if touch else None)
        a, b = bands(ours)[: len(count)], bands(tensor(real))[: len(count)]
        most = b.max(1).values
        now, off = 0, []
        for c in cuts:
            s = slice(now, now + len(c["key"]))
            now = s.stop
            here = torch.tensor(count[s], device="cuda")
            floor = most[s].quantile(0.9) - 55
            # What the vowels beside are off is the voice's fault, not the consonant's.
            d = a[s].maximum(floor) - b[s].maximum(floor)
            off.append((d - d[~here].mean(0, keepdim=True).detach().clamp(-12, 12))[here].abs().mean())
        return torch.stack(off)


def teach(ask):
    torch.cuda.set_per_process_memory_fraction(ask.memory / 16)
    torch.manual_seed(ask.seed)
    rng = np.random.default_rng(ask.seed)
    cuts = torch.load(ask.cut, weights_only=False)
    names = sorted({p for c in cuts for p, *_ in c["held"]})
    work = Work(ask.voice, signs.Table(ask.ipa))
    train, test = [c for c in cuts if c["song"] != ask.without], [c for c in cuts if c["song"] == ask.without]
    inner = [c for k, c in enumerate(train) if k % 10 == 0][:48]
    train = [c for k, c in enumerate(train) if k % 10]

    def judge(some, touch):
        with torch.no_grad():
            return torch.cat([work.distance(some[k : k + 4], touch, 7) for k in range(0, len(some), 4)]).cpu().numpy()

    touch = Touch(ask.kind, names).cuda()
    best = torch.optim.AdamW(touch.parameters(), 0.01 if ask.kind == "each" else 2e-3, weight_decay=0.01)
    base = {n: judge(s, None) for n, s in (("songs taught", inner), ("song unseen", test)) if s}
    kept, least = None, np.inf
    for step in range(ask.steps + 1):
        if step % 100 == 0:
            touch.eval()
            now = judge(inner, touch).mean()
            print(step, f"{now:.3f} (rules {base['songs taught'].mean():.3f})", flush=True)
            if now < least:
                kept, least = {k: v.detach().clone() for k, v in touch.state_dict().items()}, now
            touch.train()
        loss = work.distance([train[k] for k in rng.integers(len(train), size=4)], touch, int(rng.integers(1 << 30))).mean()
        best.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(touch.parameters(), 1.0)
        best.step()
    touch.load_state_dict(kept)
    touch.eval()
    torch.save({"kind": ask.kind, "names": names, "state": kept}, ask.out)
    if test:
        got = judge(test, touch)
        gain = base["song unseen"] - got
        sounds = {p: [g for g, c in zip(gain, test) if len(c["held"]) == 1 and c["held"][0][0] == p] for p in names}
        old = [c["held"][0][0] in {p for x in train for p, *_ in x["held"]} for c in test]
        print(f"RESULT {ask.kind} without {ask.without} seed {ask.seed}: rules {base['song unseen'].mean():.3f}, now {got.mean():.3f}, gain {gain.mean():.3f} +- {gain.std() / math.sqrt(len(gain)):.3f}; sounds taught {gain[old].mean():.3f}; "
              + " ".join(f"{p} {np.mean(g):+.2f}({len(g)})" for p, g in sounds.items() if len(g) > 2), flush=True)


def main():
    ask = argparse.ArgumentParser()
    does = ask.add_subparsers(dest="does", required=True)
    one = does.add_parser("cut")
    for name in ("one", "two", "shared", "material", "out"):
        one.add_argument(name)
    one.add_argument("--who", default="f")
    two = does.add_parser("teach")
    for name in ("cut", "voice", "shared", "out"):
        two.add_argument(name)
    two.add_argument("--kind", choices=["each", "net"], default="net")
    two.add_argument("--without", default="none")
    two.add_argument("--seed", type=int, default=1)
    two.add_argument("--steps", type=int, default=600)
    two.add_argument("--memory", type=float, default=2.0)
    for x in (one, two):
        x.add_argument("--ipa", default=HERE.parents[2] / "assets/data/sounds/ipa.toml")
    ask = ask.parse_args()
    {"cut": cut, "teach": teach}[ask.does](ask)


if __name__ == "__main__":
    main()
