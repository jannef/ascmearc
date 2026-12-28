"""Where a low note's first two partials go: the recording, the network at each player's own place, and the game's players.

    low_first.py LESSONS.pt ID FROM TO NAME=CHECKPOINT-rest.pt=ARTISTS.toml ...

dB of the note's strongest partial, held stretches of 0.3 s; each recorded player counts alike, however many notes they have. *Own places*: ours less the recording, the same notes by that player's own curves, learned and
kept takes apart. *The game's places*: still notes 6 dB under and 2 over the middle, against the players' mean near those loudnesses; `recordings` leaves each player out in turn, for what a real one is off."""
import collections
import sys
import tomllib
from pathlib import Path

import numpy as np

sys.path[:0] = [str(Path(__file__).resolve().parent.parent / d) for d in ("clarinet", "instruments", "curves")]
import calm  # noqa: E402  # isort: skip
import torch  # noqa: E402
import voice as instrument  # noqa: E402

HOP, RATE, W = instrument.HOP, instrument.RATE, 60
LOUD, OFF = (-6, 2), 6


def first(y, f0):
    power, hertz = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 17)) ** 2, np.fft.rfftfreq(1 << 17, 1 / RATE)
    p = np.array([power[abs(hertz - k * f0) < 0.25 * f0].max() for k in range(1, 13)])
    return 10 * np.log10(p / p.max())[:2]


def stretches(t, low, high):
    """[first frame, key, loudness] of 0.3 s of one held note."""
    f, level, unlike = (t[k].numpy().astype(float) for k in ("f0", "level", "unlike"))
    key = 69 + 12 * np.log2(np.maximum(f, 20) / 440)
    for a in range(0, len(f) - W, W):
        k = np.median(key[a : a + W])
        if (unlike[a : a + W] < 0.5).all() and np.ptp(key[a : a + W]) < 1 and low - 0.5 <= k < high + 0.5 and level[a : a + W].min() > level.max() - 40:
            yield a, int(round(k)), level[a : a + W].mean(), np.median(f[a : a + W])


def main():
    lessons, who, low, high, *nets = sys.argv[1:]
    low, high = int(low), int(high)
    takes = {t["id"]: t for t in torch.load(lessons + ".0", map_location="cpu") if not t["id"].endswith(("-watched", "+loud"))}
    learned = [t for t in takes.values() if t["part"] == "train"]
    middle = {s: float(torch.cat([t["level"][(t["unlike"] < 0.5) & (t["level"] > t["level"].max() - 25)] for t in learned if t["singer"] == s]).median()) for s in {t["singer"] for t in learned}}
    cut = lambda t, a: t["sound"].numpy().ravel()[a * HOP : (a + W) * HOP].astype(float) / 32767
    at = {i: [(a, k, l, f0, first(cut(t, a), f0)) for a, k, l, f0 in stretches(t, low, high) if len(cut(t, a)) == W * HOP] for i, t in takes.items()}
    heard = collections.defaultdict(lambda: collections.defaultdict(list))
    for i, some in at.items():
        if takes[i]["part"] == "train":
            for _, k, l, _, p in some:
                for j, d in enumerate(LOUD):
                    if abs(l - middle[takes[i]["singer"]] - d) < 4:
                        heard[k, j][takes[i]["singer"]].append(p)
    heard = {q: {s: np.median(v, 0) for s, v in of.items() if len(v) >= 2} for q, of in sorted(heard.items())}
    heard = {q: of for q, of in heard.items() if of}
    print(f"{len(heard)} of {2 * (high - low + 1)} readings have a player:", " ".join(f"{k}{'sl'[j]}:{len(of)}" for (k, j), of in heard.items()))
    alone = [(q, s, v - np.mean([u for o, u in of.items() if o != s], 0)) for q, of in heard.items() if len(of) > 1 for s, v in of.items()]
    print("recordings, one player against the others: over", OFF, "off, first and second:", *(f"{np.mean([abs(d[h]) > OFF for *_, d in alone]):.0%}" for h in (0, 1)), f"of {len(alone)}")
    for net in nets:
        name, checkpoint, toml = net.split("=")
        voice, names, _ = calm.load(checkpoint)
        print(f"\n== {name}: own places, ours less the recording, first and second partial (stretches); by key the first")
        off = collections.defaultdict(list)
        for i, some in at.items():
            if not some:
                continue
            t = takes[i]
            begin, end = max(0, some[0][0] - 200), min(len(t["f0"]), some[-1][0] + W + 200)
            part = {k: v[begin:end] if torch.is_tensor(v) and v.dim() and len(v) == len(t["f0"]) else v for k, v in t.items()}
            ours = instrument.play(voice, instrument.given(part, names), 1).numpy().ravel().astype(float)
            for a, k, _, f0, p in some:
                y = ours[(a - begin) * HOP : (a - begin + W) * HOP]
                if len(y) == W * HOP:
                    off[t["singer"], "learned" if t["part"] == "train" else "kept"].append((k, *(first(y, f0) - p)))
        for (s, part), v in sorted(off.items()):
            v = np.array(v)
            for a, b in ((low, 39), (40, high)):
                g = v[(v[:, 0] >= a) & (v[:, 0] <= b)]
                if len(g):
                    print(f"  {s} {part:7} {a} to {b}: {np.median(g[:, 1]):+4.0f} {np.median(g[:, 2]):+4.0f} ({len(g)})", " ".join(f"{int(k)}:{np.median(g[g[:, 0] == k, 1]):+.0f}" for k in np.unique(g[:, 0])))
        seats = next(p for k, p in voice.net.named_parameters() if k.endswith("trunk.who.weight"))
        n = 280
        sung = torch.ones(1, n, dtype=torch.bool)
        sung[:, :60] = sung[:, -60:] = False
        vowel, share = torch.zeros(1, n, instrument.hybrid.VOWELS), torch.zeros(1, seats.shape[0])
        vowel[..., 0] = share[0, 0] = 1
        for i, a in enumerate(a for a in tomllib.loads(Path(toml).read_text())["artist"] if a["id"] == who):
            with torch.no_grad():
                seats[0] = torch.tensor(a["voice"], dtype=seats.dtype)
            voice.net.size = a.get("size", 1.0)
            level, bright = a["usual"][0]
            row = []
            for (k, j), of in heard.items():
                f0 = 440 * 2 ** ((k - 69) / 12)
                told = torch.where(sung, torch.tensor(level + LOUD[j]), torch.tensor(-34.0))
                y = instrument.play(voice, [torch.full((1, n), f0), told, torch.full((1, n), bright), sung, vowel, share], 1).numpy().ravel()[int(0.5 * RATE) : int(1.1 * RATE)]
                row.append(first(y, f0) - np.mean(list(of.values()), 0))
            row = np.array(row)
            deep = np.array([k <= 40 for k, _ in heard])
            told = ", ".join(f"first {(abs(row[w, 0]) > OFF).sum()}, second {(abs(row[w, 1]) > OFF).sum()} of {w.sum()} {name}" for w, name in ((deep, "to key 40"), (~deep, "over it")))
            print(f"  the game's {i + 1}: over {OFF} off: {told} | first by key", " ".join(f"{k}{'sl'[j]}:{x:+.0f}" for (k, j), x in zip(heard, row[:, 0])), flush=True)


if __name__ == "__main__":
    main()
