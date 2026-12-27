"""The lessons for the last round: the same takes, brightness over the edge that moves with the pitch, and how much breath is in the voice.

    again.py SHARED RECORDINGS MATERIAL.pt OUT_SHARED OUT_MATERIAL.pt [--jobs 8]

OUT_SHARED is for the performer (`../curves/train.py`), OUT_MATERIAL.pt.N for the two that make the sound (`train.py`); both of the same takes and the same pitches as before.
`air`: dB of what lies between the partials from 1200 to 6000 Hz over the partials there, read along the pitch (`../scratch.py`) in windows of 16 cycles, smoothed, less the
singer's own middle over all learning takes; 0 where nothing can be read. `INPUTS.md`, the sound network's row 1.
"""
import argparse
import csv
import glob
import os
import shutil
import sys
from multiprocessing import Pool
from pathlib import Path

for name in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS"):
    os.environ[name] = "1"
HERE = Path(__file__).resolve().parent

import numpy as np

LOW, HIGH = 1200, 6000


def tool(name):
    """A module of `../curves` or of `..`: `measure` is the name of one here too."""
    import importlib

    kept = {n: sys.modules.pop(n, None) for n in ("measure", "scratch")}
    sys.path[:0] = [str(HERE.parent), str(HERE.parent / "curves")]
    out = importlib.import_module(name)
    del sys.path[:2]
    for n, m in kept.items():
        sys.modules.pop(n, None)
        if m:
            sys.modules[n] = m
    return out


def air(x, key, level):
    """Seconds, and dB of the gaps over the partials there, of the windows that lie in one sung stretch."""
    scratch = tool("scratch")
    ok = ~np.isnan(key)
    if ok.sum() < 40:
        return np.zeros(0), np.zeros(0)
    loud = ok & (level > np.percentile(level[ok], 80) - 20)
    straight = np.interp(np.arange(len(key)), np.flatnonzero(ok), key[ok])
    y, seconds, _ = scratch.along(x, straight)
    n = scratch.CYCLES * scratch.POINTS
    starts = np.arange(0, len(y) - n, n // 4)
    starts = np.array([s for s in starts if loud[int(100 * seconds[s]) : int(100 * seconds[s + n]) + 1].all()], int)
    if not len(starts):
        return np.zeros(0), np.zeros(0)
    power = np.abs(np.fft.rfft(np.stack([y[s : s + n] for s in starts]) * np.hanning(n))) ** 2
    bins = np.arange(power.shape[1])
    near = bins % scratch.CYCLES
    tone, gap = (near <= 2) | (near >= scratch.CYCLES - 2), (near >= scratch.CYCLES // 4) & (near <= 3 * scratch.CYCLES // 4)
    at = seconds[starts + n // 2]
    first = 440 * 2 ** ((np.interp(100 * at, np.arange(len(straight)), straight) - 69) / 12)
    hertz = bins[None] / scratch.CYCLES * first[:, None]
    here = (hertz >= LOW) & (hertz < HIGH)
    share = scratch.CYCLES / (scratch.CYCLES // 2 + 1)
    return at, 10 * np.log10(((power * (here & gap)).sum(1) * share + 1e-20) / ((power * (here & tone)).sum(1) + 1e-20))


def job(asked):
    row, shared, root, out = asked
    measure = tool("measure")
    old = dict(np.load(shared / "curves" / f"{row['id']}.npz"))
    x = measure.read(root / row["file"])
    level, bright = measure.level_and_bright(x, old["key"])
    at, more = air(x, old["key"].astype(float), old["level"].astype(float))
    np.savez_compressed(out / "curves" / f"{row['id']}.npz", **old | {"bright": bright.astype(np.float32), "air_at": at, "air": more})
    return row["id"], float(np.abs(level - old["level"]).max()), float(np.median(more)) if len(more) else np.nan


def main():
    ask = argparse.ArgumentParser()
    for name in ("shared", "recordings", "material", "out", "out_material"):
        ask.add_argument(name, type=Path)
    ask.add_argument("--jobs", type=int, default=8)
    ask = ask.parse_args()
    (ask.out / "curves").mkdir(parents=True)  # never over one that is there
    shutil.copytree(ask.shared / "scores", ask.out / "scores")
    shutil.copy(ask.shared / "split.csv", ask.out)
    rows = [r for r in csv.DictReader(open(ask.shared / "split.csv")) if r["part"] in ("train", "val", "test") and (ask.shared / "curves" / f"{r['id']}.npz").exists()]
    with Pool(ask.jobs) as pool:
        got = {i: (off, air_) for i, off, air_ in pool.imap_unordered(job, [(r, ask.shared, ask.recordings, ask.out) for r in rows], 4)}
    print(len(got), "takes; the level moved by at most", max(off for off, _ in got.values()), "dB")
    usual = {}
    for singer in sorted({r["singer"] for r in rows}):
        usual[singer] = float(np.nanmedian([got[r["id"]][1] for r in rows if r["singer"] == singer and r["part"] == "train"]))
    print("each singer's usual breath, dB:", {s: round(v, 1) for s, v in usual.items()})

    import torch

    import measure
    from material import curves
    from measure import HOP, RATE

    for part in sorted(glob.glob(f"{ask.material}.*")):
        takes = torch.load(part)
        for t in takes:
            x = t["sound"].float() / 32767
            # Where there is no pitch the edge goes from the last to the next, as in `level_and_bright`.
            key, known = np.log2(t["f0"].numpy()), np.flatnonzero(t["unlike"].numpy() < 0.25)
            sung = 2 ** np.interp(np.arange(len(key)), known, key[known]) if len(known) else np.zeros(len(key))
            _, bright = curves(x, torch.tensor(sung, dtype=torch.float32))
            t["bright"] = bright[: len(t["f0"])]
            c = np.load(ask.out / "curves" / f"{t['id']}.npz")
            there = np.zeros(len(t["f0"]))
            if len(c["air"]) > 2:
                more = np.convolve(np.pad(c["air"], 2, mode="edge"), np.ones(5) / 5, "valid") - usual[t["singer"]]
                there = np.clip(np.interp(np.arange(len(there)) * HOP / RATE, c["air_at"], more), -10, 15)
            t["air"] = torch.tensor(there, dtype=torch.float32)
        torch.save(takes, f"{ask.out_material}.{part.rsplit('.', 1)[1]}")
        print(part, len(takes), flush=True)


if __name__ == "__main__":
    main()
