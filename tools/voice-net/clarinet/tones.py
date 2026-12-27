"""Single notes and scales as takes of the lessons, beside those of `../instruments/takes.py` (README.md).

    tones.py PICKED.json FOLDER OUT [--jobs 4]            PICKED: [{file, player, id}], files under FOLDER by their flat names; OUT as `takes.py` makes it
    tones.py lessons OUT OLD_SHARED OLD_MATERIAL LESSONS.pt.0      needs ../singer's Python and a graphics card
    tones.py judge OUT NAME=FOLDER...                              the takes kept out, as `calm.py` played them, by the notes' height
"""

import csv
import json
import multiprocessing
import re
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "instruments")]
AGAIN = 5  # how often the phrases' takes count


def one(job):
    import soundfile
    import takes
    from near import measure
    from scipy.signal import butter, resample_poly, sosfiltfilt

    row, folder, out = job
    name = re.sub(r"[^\w.\-]+", "_", row["file"])
    x, rate = soundfile.read(folder / name, always_2d=True)
    x = x.mean(1)
    if rate != measure.RATE:
        g = np.gcd(rate, measure.RATE)
        x = resample_poly(x, measure.RATE // g, rate // g)
    x = sosfiltfilt(butter(4, 90, "high", fs=measure.RATE, output="sos"), x)
    level, _ = measure.level_and_bright(x)
    loud = np.flatnonzero(level > np.percentile(level, 95) - 35)
    if not len(loud):
        return None
    x = x[max(loud[0] - 20, 0) * measure.HOP : (loud[-1] + 20) * measure.HOP]
    level, bright = measure.level_and_bright(x)
    key, harm = takes.pitch(x, level, "clarinet")
    voiced = ~np.isnan(key)
    if voiced.sum() < 80 or np.median(harm[voiced]) < 0.85:
        return None
    edges = np.flatnonzero(np.diff(np.concatenate([[0], voiced, [0]])))
    # A new note where the pitch stays on another key.
    notes, now = [], np.round(np.where(voiced, key, -1))
    for a, b in zip(edges[::2], edges[1::2]):
        cut = [a, *(k for k in range(a + 5, b - 5) if now[k] != now[k - 1] and (now[k : k + 6] == now[k]).all()), b]
        notes += [[u / 100, v / 100, int(np.median(now[u:v]))] for u, v in zip(cut, cut[1:]) if v - u > 5]
    if not notes:
        return None
    take = row["take"]
    np.save(out / "sound" / f"{take}.npy", x.astype(np.float32))
    np.savez_compressed(out / "curves" / f"{take}.npz", key=key.astype(np.float32), level=level.astype(np.float32), bright=bright.astype(np.float32),
                        voiced=voiced.astype(np.float32), harm=harm.astype(np.float32))
    (out / "scores" / f"{take}.json").write_text(json.dumps({"id": take, "tuning": 0.0, "notes": notes}))
    return take, row["player"], len(x) / measure.RATE, float(np.median(key[voiced])), float(np.median(level[voiced]))


def main(picked, folder, out, jobs=4):
    out = Path(out)
    for name in ("sound", "curves", "scores"):
        (out / name).mkdir(parents=True, exist_ok=True)
    rows = sorted(json.load(open(picked)), key=lambda r: (r["player"], r["id"]))
    for k, r in enumerate(rows):
        r["take"] = f"{r['player']}_{r['id']}"
    with multiprocessing.get_context("spawn").Pool(jobs) as pool:
        got = [g for g in pool.map(one, [(r, Path(folder), out) for r in rows], 4) if g]
    with open(out / "split.csv", "w", newline="") as f:
        table = csv.writer(f, lineterminator="\n")
        table.writerow(["id", "singer", "section", "group", "manner", "part"])
        for k, (take, player, *_) in enumerate(got):
            table.writerow([take, player, "clarinet", take, "normal", "test" if k % 6 == 5 else "train"])
    for player in sorted({g[1] for g in got}):
        mine = [g for g in got if g[1] == player]
        print(player, len(mine), "takes,", round(sum(g[2] for g in mine) / 60, 1), "minutes, keys", round(min(g[3] for g in mine)), "to", round(max(g[3] for g in mine)), ", loudness", np.percentile([g[4] for g in mine], [5, 50, 95]).round(1))
    print(len(rows) - len(got), "left out")


def lessons(shared, old_shared, old_material, out):
    import torch
    import voice
    from calm import by_curve

    was = [by_curve(t, old_shared) for t in torch.load(old_material)]
    voice.lessons(Path(shared), Path(shared) / "split.csv", str(out).removesuffix(".0"), "clarinet")
    new = [by_curve(t, shared) for t in torch.load(out)]
    phrases = [t for t in was if t["part"] == "train"]
    all_ = was + phrases * (AGAIN - 1) + new
    torch.save(all_, out)
    for player in sorted({t["singer"] for t in all_}):
        print(player, round(sum(len(t["sound"]) for t in all_ if t["singer"] == player and t["part"] == "train") / voice.RATE / 60, 1), "minutes heard")


def judge(shared, *folders):
    import near

    shared = Path(shared)
    kept = [r["id"] for r in csv.DictReader(open(shared / "split.csv")) if r["part"] == "test"]
    print(f"{'':12}{'keys':>10}{'takes':>7}{'in time':>9}{'at rest':>9}{'all':>7}   (dB, the middle take), and all by player")
    for name, folder in (f.split("=") for f in folders):
        for low, high in ((0, 57), (57, 76), (76, 200)):
            got = []
            for take in kept:
                notes = [n for n in json.loads((shared / "scores" / f"{take}.json").read_text())["notes"] if low <= n[2] < high and n[1] - n[0] > 0.15]
                if not notes:
                    continue
                notes = [[round(100 * a), round(100 * b), k] for a, b, k in notes]
                real, ours = (np.load(Path(at) / f"{take}.npy").astype(float) for at in (shared / "sound", folder))
                far = near.colour(ours, real, notes)
                got.append((take.split("_")[0], far["colour in time"], far["colour at rest"], far["all"]))
            middle = np.median([g[1:] for g in got], 0)
            each = {p: round(float(np.median([g[3] for g in got if g[0] == p])), 1) for p in sorted({g[0] for g in got})}
            print(f"{name:12}{low:5}-{high - 1:<4}{len(got):7}{middle[0]:9.2f}{middle[1]:9.2f}{middle[2]:7.2f}   {each}")


if __name__ == "__main__":
    if sys.argv[1] == "judge":
        judge(*sys.argv[2:])
    elif sys.argv[1] == "lessons":
        lessons(*sys.argv[2:])
    else:
        main(*sys.argv[1:4])
