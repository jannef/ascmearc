"""Chooses where a network's slow standing noises rest when it sings, and writes that into its checkpoint.

    python rest.py CHECKPOINT OUT SHARED RECORDINGS [--not FILE] [--without SINGER...] [--sets 49] [--seed 11]
    python rest.py CHECKPOINT OUT --at 0.4488,-0.4167,0.2091,-0.2852     these, without a choice

In training these noises are drawn anew for every sound, as one recording differs from the next; one song wants one of them.
49 sets are tried, the first all zeros, on about ten of the women's training takes and ten of the men's: scales and arpeggios with
vibrato, without each third take and those named in FILE (one a line), which the judges use. A set costs
  how far ten bands from 200 Hz to 14 kHz lie off the recording's, dB, the middle one, women's and men's added
  + half the mean of how far the noise between partials (`../scratch.py`) lies off, dB, four bands, women and men
The cheapest is kept. Compare networks with the same `../scratch.py`: a mended measure may choose another set.
"""
import argparse
import csv
import os
import pathlib
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import soundfile
import torch

EDGES = [200, 700, 1200, 1800, 2500, 3400, 4500, 6000, 8000, 10500, 14000]
# In a process of its own: `../curves` has a `measure` too.
NOISE = """
import sys, warnings
warnings.filterwarnings("ignore")
sys.path.insert(0, sys.argv[1])
import scratch
for path in sys.argv[2:]:
    got = scratch.scratch(path)
    print(path, *[got[f"{a}-{b}"][0] for a, b in scratch.BANDS])
"""


def noise(paths, jobs=6):
    """dB between the partials in four bands, for each file."""

    def some(part):
        call = [sys.executable, "-W", "ignore", "-c", NOISE, str(pathlib.Path(__file__).resolve().parent.parent), *part]
        return subprocess.run(call, stdout=subprocess.PIPE, text=True, check=True, env=os.environ | {"OMP_NUM_THREADS": "1"}).stdout

    with ThreadPoolExecutor(jobs) as pool:
        lines = "".join(pool.map(some, [p for p in (paths[k::jobs] for k in range(jobs)) if p])).splitlines()
    return {path: np.array(values, float) for path, *values in map(str.split, lines)}


def choose(voice, singers, a):
    from measure import HOP, RATE, smooth
    from sing import SAID, on_frames, place

    shared, vowels = pathlib.Path(a.shared), dict(zip("aeiou", SAID))
    left = set(pathlib.Path(a.left).read_text().split()) if a.left else set()
    takes = []
    for sex in "fm":
        of = [r for r in csv.DictReader(open(shared / "split.csv")) if r["part"] == "train" and r["singer"][0] == sex
              and r["singer"] not in a.without and r["manner"] == "vibrato" and r["section"] in ("scales", "arpeggios")]
        free = [r for k, r in enumerate(of) if k % 3 and r["id"] not in left]
        takes += free[:: max(1, len(free) // 10)][:10]

    def bands(x, ok):
        p = torch.stft(x, 1024, HOP, window=torch.hann_window(1024).cuda(), return_complex=True).abs() ** 2
        hertz = torch.linspace(0, RATE / 2, 513).cuda()
        p = torch.stack([p[(hertz >= low) & (hertz < high)].sum(0) for low, high in zip(EDGES, EDGES[1:])], 1)
        p = (smooth(p, 9) + 1e-9).T.cpu().numpy()[:, : len(ok)]
        p = p[:, ok[: p.shape[1]]].mean(1)
        return 10 * np.log10(p / p.sum())

    draw = torch.Generator().manual_seed(a.seed)
    sets = [torch.zeros(voice.still)] + [torch.randn(voice.still, generator=draw) for _ in range(a.sets - 1)]
    off = np.zeros((len(sets), len(takes), len(EDGES) - 1))
    with tempfile.TemporaryDirectory() as folder:
        files, real = {}, []
        for n, row in enumerate(takes):
            curves = dict(np.load(shared / "curves" / f"{row['id']}.npz"))
            given = on_frames(curves, (vowels[row["vowel"]], []), len(curves["key"]) / 100)
            level = given[1][0].cpu().numpy()
            ok = (given[3][0].cpu().numpy() > 0.5) & (level > level.max() - 15)
            real.append(str(pathlib.Path(a.recordings) / row["file"]))
            x = bands(torch.tensor(soundfile.read(real[-1])[0], dtype=torch.float32).cuda(), ok)
            for k, at in enumerate(sets):
                voice.rest = at.cuda()
                torch.manual_seed(5)
                with torch.no_grad():
                    y = voice(*given, place(row["singer"], singers), start=torch.zeros(1).cuda())[0]
                off[k, n] = bands(y, ok) - x
                files[k, n] = f"{folder}/{k}_{n}.wav"
                soundfile.write(files[k, n], y.cpu().numpy(), RATE, subtype="FLOAT")
        heard = noise(real + list(files.values()))
    gap = np.array([[heard[files[k, n]] - heard[real[n]] for n in range(len(takes))] for k in range(len(sets))])
    parts = [np.array([r["singer"][0] == sex for r in takes]) for sex in "fm"]
    miss = np.array([[np.median(np.abs(off[k][p])) for p in parts] for k in range(len(sets))])
    between = np.array([[np.nanmedian(gap[k][p], 0) for p in parts] for k in range(len(sets))])
    cost = miss.sum(1) + np.abs(between).mean((1, 2)) / 2
    print("set, cost | bands off, women, men | noise off in four bands, women, men")
    for k in [0, *np.argsort(cost)[:6]]:
        print(k, cost[k].round(2), "|", miss[k].round(2), "|", between[k][0].round(1), between[k][1].round(1))
    print("kept", cost.argmin())
    return sets[int(cost.argmin())]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("checkpoint")
    p.add_argument("out")
    p.add_argument("shared", nargs="?")
    p.add_argument("recordings", nargs="?")
    p.add_argument("--not", dest="left")
    p.add_argument("--without", nargs="*", default=[], help="singers left out")
    p.add_argument("--sets", type=int, default=49)
    p.add_argument("--seed", type=int, default=11)
    p.add_argument("--at")
    a = p.parse_args()
    if a.at:
        rest = torch.tensor([float(x) for x in a.at.split(",")])
    else:
        from sing import load

        voice, singers = load(a.checkpoint)
        voice.stray = 0.0
        rest = choose(voice, singers, a)
    torch.save(torch.load(a.checkpoint, map_location="cpu") | {"rest": rest}, a.out)
    print("rest", *(round(float(x), 4) for x in rest))


if __name__ == "__main__":
    main()
