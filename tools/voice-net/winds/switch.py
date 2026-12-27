"""Whether a network is ready to take a patch's place in our pieces: its lines, and that its sound does not run off.

    switch.py lines PATCH DUMPS MUSIC OUT                   every line of our pieces on PATCH, one player each: OUT/PIECE-VOICE-K.json; DUMPS: `cargo xtask music PIECE --dump` > PIECE.txt
                                                            (the marks alone: a lane is the mix's, laid on the finished sound; told a fade of 40 dB, the performer falls silent)
    switch.py loud KIND CHECKPOINT PLACES.json CURVES OUT   on the processor, the guard off: how far its loudest 5 ms stand over what is asked, on our lines and on held and quick notes over their range
                                                            (PLACES: the players' places, [{"c1": 0.4, ...}, ...])
    switch.py cost SECONDS CHECKPOINT...                    seconds of one processor thread for a second of sound
"""

import json
import os
import sys
import tomllib
from collections import defaultdict
from multiprocessing import get_context
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / d) for d in ("clarinet", "instruments")]
LAST = Path(os.environ.get("LAST", "last"))
OVER = 6.0  # dB: louder than this over what is near is a moment told
DYNAMICS = [("soft", 0.03), ("middle", 0.5), ("loud", 0.97), ("loudest", 0.999)]


NETS = {}  # each process's own


def lines(patch, dumps, music, out):
    import contextlib
    import io

    from section import notes

    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    for dump in sorted(Path(dumps).glob("*.txt")):
        piece = Path(music) / f"{dump.stem}.toml"
        if not piece.exists():
            continue
        marks = out / "marks.txt"
        marks.write_text("".join(line for line in open(dump) if not line.startswith("lane ")))
        patches = {v["id"]: v.get("patch") for v in tomllib.loads(piece.read_text()).get("play", {}).get("voice", [])}
        sounding = {w[4][2:] for w in map(str.split, open(dump)) if w[:1] == ["note"]}
        for w in [line.split() for line in open(dump) if line.startswith("channel ")]:
            if patches.get(w[2]) != patch or w[1] not in sounding:
                continue
            whole = out / f"{dump.stem}-{w[2]}.whole"
            with contextlib.redirect_stdout(io.StringIO()):
                notes(str(marks), int(w[1]), "0", "100000", str(whole))
            score = json.loads(whole.read_text())
            whole.unlink()
            players = []
            for n in sorted(score["notes"], key=lambda n: (round(n[0], 3), -n[2])):  # the highest to the first who is free
                free = next((p for p in players if p[-1][1] < n[0] + 0.05), None)
                if free is None:
                    players.append(free := [])
                elif free[-1][1] > n[0]:
                    free[-1][1] = n[0]
                free.append(list(n))
            usual = float(np.median([n[3] for n in score["notes"]]))
            for k, own in enumerate(players):
                (out / f"{dump.stem}-{w[2]}-{k + 1}.json").write_text(json.dumps({**score, "notes": own, "usual": usual}))
        marks.unlink()


def on_processor():
    import torch

    torch.Tensor.cuda = torch.nn.Module.cuda = lambda self, *a, **k: self
    load = torch.load
    torch.load = lambda *a, **k: load(*a, **{**k, "map_location": "cpu"})
    torch.set_num_threads(1)
    torch.set_grad_enabled(False)


def power(x, hop):
    n = len(x) // hop
    return 10 * np.log10((x[: n * hop].reshape(n, hop) ** 2).mean(1) + 1e-12)


def most(x, reach=10):
    return np.lib.stride_tricks.sliding_window_view(np.pad(x, reach, mode="edge"), 2 * reach + 1).max(1)


def job(ask):
    """One line at one place: [seconds, the most over what is asked, seconds over OVER, where, the notes as wholes less what is asked]."""
    checkpoint, place, name, key, level, bright, on, over, seed = ask
    import calm
    import torch
    import voice

    if torch.is_grad_enabled():
        on_processor()
    if checkpoint not in NETS:
        NETS[checkpoint] = calm.load(checkpoint)
    net, names, _ = NETS[checkpoint]
    net.guard = False
    who = torch.zeros(1, len(names))
    for n, v in place.items():
        who[0, names.index(n)] = v
    shares = torch.zeros(1, len(key), voice.hybrid.VOWELS)
    shares[..., 0] = 1
    given = [torch.as_tensor(np.asarray(v), dtype=torch.float32)[None] for v in (440 * 2 ** ((key - 69) / 12), level, bright, on)]
    sound, step = [], 6000
    for a in range(0, len(key), step):
        cut = [v[:, a : a + step] for v in (*given, shares)]
        if cut[0].shape[1] > 20:
            sound.append(voice.play(net, [*cut, who], seed + a).numpy()[: cut[0].shape[1] * voice.HOP])
    p = power(np.concatenate(sound), voice.HOP)
    asked = most(level) + over
    asked = np.maximum(asked, asked.max() - 30)
    n = min(len(p), len(asked))
    far = p[:n] - asked[:n]
    far[:4] = -99
    held = on[:n] & (level[:n] > level.max() - 25)
    return name, n * voice.HOP / voice.RATE, float(far.max()), float((far > OVER).sum() * voice.HOP / voice.RATE), float(far.argmax() * voice.HOP / voice.RATE), float(key[far.argmax()]), float(np.median((p[:n] - level[:n] - over)[held])) if held.any() else 0.0


def loud(kind, checkpoint, places, curves, out):
    import torch

    on_processor()
    import calm  # noqa: F401  puts its folders in front
    import voice

    places = json.loads(Path(places).read_text())
    ends = ("-watched", "+loud")
    takes = list({t["id"]: t for t in torch.load(LAST / "net" / f"{kind}.pt.0") if t["part"] == "train" and not t["id"].endswith(ends)}.values())
    players = sorted({p for place in places for p in place})
    of = {p: [t for t in takes if t["singer"] == p] for p in players}
    middle = {p: np.array(voice.middle(of[p])) for p in players}
    held = lambda t: (t["unlike"] < 0.25).numpy() & (t["level"] > t["level"].max() - 25).numpy()
    levels = {p: np.concatenate([t["level"].numpy()[held(t)] for t in of[p]]) for p in players}
    # What 5 ms of real playing have over the measured loudness near them, and how far a real sound goes over that.
    over = [(most(power(t["sound"].numpy() / 32767, voice.HOP)), most(t["level"].numpy()), held(t)) for t in takes if t["singer"] in players]
    cut = [(a[: min(map(len, (a, b, h)))] - b[: min(map(len, (a, b, h)))])[h[: min(map(len, (a, b, h)))]] for a, b, h in over]
    middles = float(np.median(np.concatenate(cut)))
    print(f"recordings: 5 ms stand {middles:.1f} dB over the measured loudness near; one in a hundred {np.quantile(np.concatenate(cut), 0.99) - middles:+.1f} over that, the most {max(c.max() for c in cut if len(c)) - middles:+.1f}", flush=True)
    blend = lambda place, x: sum(v * x[p] for p, v in place.items()) / sum(place.values())
    asks, low, high = [], 200, 0
    for i, file in enumerate(sorted(Path(curves).glob("*.curves.npz"))):
        x, notes = (np.load(file)[k] for k in ("x", "notes"))
        low, high = min(low, notes[:, 2].min()), max(high, notes[:, 2].max())
        t = np.arange(int(len(x) / 100 * voice.RATE) // voice.HOP) * voice.HOP / voice.RATE * 100
        key, level, bright = (np.interp(t, np.arange(len(x)), c) for c in x.T)
        on = level >= -29
        near = np.convolve(on, np.ones(121), "same") > 0  # the long rests are not played
        key, level, bright, on = key[near], level[near], bright[near], on[near]
        for k, place in list(enumerate(places))[i % len(places) :: len(places)]:  # each line at one place, by turns
            m = blend(place, middle)
            asks.append((checkpoint, place, ("lines", k, file.name.split(".")[0]), key, np.where(on, level + m[0], -34.0), bright + m[1], on, middles, 100 * i + k))
    step = voice.HOP / voice.RATE
    for kind_of, n, times in (("held", 400, 1), ("quick", 24, 8)):
        for name, share in DYNAMICS:
            for k, place in enumerate(places):
                top, colour = blend(place, {p: np.quantile(v, share) for p, v in levels.items()}), blend(place, middle)[1]
                for lighter in (-8, 0, 8):
                    for key in range(int(low), int(high) + 1):
                        t = np.arange(n) * step
                        level = np.concatenate([np.full(40, -34.0), np.tile(np.where((t < 0.01) | (t > n * step - 0.015), top - 12, top), times), np.full(40, -34.0)])
                        asks.append((checkpoint, place, (f"{kind_of} {name}", k, f"key {key}, brightness {lighter:+d}"), np.full(len(level), float(key)), level, np.full(len(level), colour + lighter), level > -30, middles, key))
    if part := os.environ.get("PART"):  # lines, held, quick: one at a time, a quarter of an hour each
        asks = [a for a in asks if a[2][0].startswith(part)]
    with get_context("spawn").Pool(int(os.environ.get("CPU", "4"))) as pool:
        got = list(pool.imap_unordered(job, asks, chunksize=4))
    groups = defaultdict(list)
    for (what, k, where), *q in got:
        groups[what, k if what == "lines" else "all"].append((where, k, *q))
    report = []
    for (what, k), q in sorted(groups.items(), key=str):
        w = max(q, key=lambda r: r[3])
        loudest = max(q, key=lambda r: r[7])
        report.append(f"{what}, place {k}: {sum(r[2] for r in q) / 60:.0f} min; most {w[3]:+.1f} dB ({w[0]}, place {w[1]}, at {w[5]:.2f} s, key {w[6]:.1f}); over {OVER:.0f} dB {sum(r[4] for r in q):.2f} s; the middle of a line or note less what is asked {np.median([r[7] for r in q]):+.1f}, most {loudest[7]:+.1f} ({loudest[0]})")
    print("\n".join(report))
    Path(out).write_text(json.dumps(sorted(got, key=str)))


def cost(seconds, *checkpoints):
    import time

    import torch

    on_processor()
    import calm
    import voice

    n = int(float(seconds) * voice.RATE / voice.HOP)
    for checkpoint in checkpoints:
        path, ms = checkpoint.split("=") if "=" in checkpoint else (checkpoint, "150")
        os.environ["CALM"] = ms
        net, names, _ = calm.load(path)
        who = torch.zeros(1, len(names))
        who[0, 0] = 1
        shares = torch.zeros(1, n, voice.hybrid.VOWELS)
        shares[..., 0] = 1
        given = [torch.full((1, n), v) for v in (300.0, 20.0, -17.0, 1.0)]
        took = []
        for k in range(5):
            at = time.process_time()
            voice.play(net, [*given, shares, who], k)
            took.append(time.process_time() - at)
        print(f"{path}, calmed {ms} ms: {np.median(took) / float(seconds):.4f} s for a second, {sum(p.numel() for p in net.parameters())} numbers")


if __name__ == "__main__":
    globals()[sys.argv[1]](*sys.argv[2:])
