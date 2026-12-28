"""The bars of README.md's "Agreed" (`strings-share-1`) that no other judge reads: held noise in two bands by keys, and loudness.  low_bars.py MATERIAL PLAYS TODAY NEW
PLAYS holds TODAY-1 ... NEW-4, a take a file. Notes are the takes' own labelled pitch, 0.6 s and more. Distances are the size of the median of ours less the recording's."""
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "singer"), str(HERE.parent / "curves")]
STRETCHES = ((36, 44), (44, 48), (48, 55), (55, 62), (62, 68), (68, 128))
BANDS = "0.2 to 1.2 kHz", "1.2 to 3 kHz"
LOUD = {"pp": "soft", "ff": "loud"}  # the third and fourth letter of a take; any other is middle
PLAYERS = {"viola": "a", "cello": "c"}
FRAME = 220 / 441  # a label's hundredths of a second (`../singer/measure.py` HOP), not quite a half


def notes(key, unlike):
    """[on, off, key] in hundredths of a second: runs within half a semitone of their middle, sounding throughout."""
    out, begin = [], 0
    for t in range(1, len(key) + 1):
        if t == len(key) or unlike[t] >= 0.25 or abs(key[t] - np.median(key[max(begin, t - 40) : t])) > 0.5:
            if t - begin >= 120:
                out.append([begin * FRAME, t * FRAME, float(np.median(key[begin:t]))])
            begin = t + (t < len(key) and unlike[t] >= 0.25)
    return out


def read(job):
    import near
    import proof
    from near import scratch

    part, take, name, path, held = job
    scratch.LOWEST, scratch.HIGHEST = proof.RANGE[part]
    x = np.load(path).astype(float)
    x = x / 32767 if abs(x).max() > 2 else x
    out = []
    for on, off, key in held:
        begin = int(max(on - 10, 0))
        y = x[begin * 441 : int((off + 10) * 441)]
        file = Path(tempfile.mktemp(suffix=".wav"))
        proof.write(file, y / abs(y).max() * 0.5)
        noise = near.noise(file, [[on - begin, off - begin, key]])[:2]
        file.unlink()
        middle = x[int((on + 15) * 441) : int((off - 10) * 441)]
        out.append([key, *noise, 10 * np.log10(np.mean(middle**2) + 1e-12)])
    return part, take, name, np.array(out).reshape(-1, 4)


def main():
    import torch

    material, plays, *names = sys.argv[1:]
    takes = {}
    for at in sorted(Path(material).parent.glob(Path(material).name + ".*")):
        takes |= {t["id"]: t for t in torch.load(at, map_location="cpu")}
    jobs, home = [], Path(tempfile.mkdtemp())
    for part, letter in PLAYERS.items():
        for name, t in takes.items():
            if t["singer"][0] != letter or not (Path(plays) / f"{names[0]}-1" / f"{name}.npy").exists():
                continue
            held = notes(69 + 12 * np.log2(np.maximum(t["f0"].numpy(), 20) / 440), t["unlike"].numpy())
            np.save(home / f"{name}.npy", t["sound"].numpy())
            jobs += [(part, name, "real", home / f"{name}.npy", held)]
            jobs += [(part, name, f"{n}-{d}", Path(plays) / f"{n}-{d}" / f"{name}.npy", held) for n in names for d in range(1, 5)]
    with ProcessPoolExecutor(4) as pool:
        got = {r[:3]: r[3] for r in pool.map(read, jobs)}
    for part in PLAYERS:
        for kind in ("learned", "kept"):
            ids = [t for (p, t, n) in got if p == part and n == "real" and (takes[t]["part"] == "train") == (kind == "learned")]
            if not ids:
                continue
            real = np.concatenate([got[part, t, "real"] for t in ids])
            loud = np.concatenate([[LOUD.get(t[2:4], "middle")] * len(got[part, t, "real"]) for t in ids])
            off = {n: np.array([np.concatenate([got[part, t, f"{n}-{d}"] for t in ids]) - real for d in range(1, 5)]) for n in names}
            print(f"\n{part}, {kind}: ours less the recording, dB ({', then '.join(names)}; the draws' mean); loudness less its middle over the takes")
            for lo, hi in STRETCHES:
                here = (real[:, 0] >= lo - 0.5) & (real[:, 0] < hi - 0.5)
                if not here.any():
                    continue
                tell = []
                for j, what in ((1, BANDS[0]), (2, BANDS[1]), (3, "loudness")):
                    each = [np.nanmedian(o[:, here, j] - (np.nanmedian(o[..., 3]) if j == 3 else 0), axis=1).mean() for o in off.values()]
                    tell.append(f"{what} {each[0]:+.1f} {each[1]:+.1f} ({abs(each[1]) - abs(each[0]):+.1f} farther)")
                print(f"  keys {lo} to {hi - 1}, {here.sum()} notes:", "; ".join(tell))
            here = (real[:, 0] >= 47.5) & (real[:, 0] < 54.5)
            for j, band in enumerate(BANDS, 1):
                rows = {q: [float(np.nanmedian(o[:, here & (loud == q), j], axis=1).mean()) for o in off.values()] for q in ("soft", "middle", "loud") if (here & (loud == q)).any()}
                if rows:
                    far = np.abs(list(rows.values())).mean(0)
                    print(f"  bar 1, keys 48 to 54, {band}:", ", ".join(f"{q} {a:+.1f} {b:+.1f} ({(here & (loud == q)).sum()})" for q, (a, b) in rows.items()), f"| mean distance {far[0]:.1f}, {far[1]:.1f}: {far[0] - far[1]:+.1f} dB nearer")


if __name__ == "__main__":
    main()
