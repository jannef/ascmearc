"""What a fourth curve could tell the network, before any is taught it (README.md).

    fourth.py SHARED PLAYED ID...        PLAYED/ID.npy: the takes as `calm.py` plays them; needs ../curves' Python
"""

import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "instruments"))
import near  # noqa: E402
from near import measure  # noqa: E402

NAMES = ("air", "odd", "top", "low")


def candidates(x, key):
    """[frames, 4], dB; `key` a hundredth of a second, no gaps."""
    n = 4096
    out = []
    window = np.hanning(n)
    f = np.fft.rfftfreq(n, 1 / measure.RATE)
    frames = measure.frames(x, n)[: len(key)]
    for at in range(0, len(frames), 1000):
        power = np.abs(np.fft.rfft(frames[at : at + 1000] * window)) ** 2 + 1e-12
        f0 = 440 * 2 ** ((key[at : at + 1000] - 69) / 12)
        turn = f[None] / f0[:, None]
        off = np.abs(turn - np.round(turn))
        order = np.round(turn)
        sum_ = lambda where: (power * where).sum(1) + 1e-12
        tone = off < 0.2
        many = lambda which: sum_(tone & np.isin(order, which))
        band = lambda a, b: (f >= a) & (f < b)
        out.append(np.stack([
            sum_((off > 0.3) & band(1000, 6000)) / sum_(tone & band(1000, 6000)),
            many([2, 4, 6]) / many([3, 5, 7]),
            sum_(band(4000, 12000)) / sum_(band(1500, 4000)),
            many([2, 3, 4, 5]) / many([1]),
        ], 1))
    return 10 * np.log10(np.concatenate(out))


def one(job):
    shared, played, take = job
    score = json.loads((shared / "scores" / f"{take}.json").read_text())
    real, ours = np.load(shared / "sound" / f"{take}.npy").astype(float), np.load(played / f"{take}.npy").astype(float)
    data = np.load(shared / "curves" / f"{take}.npz")
    key = data["key"].astype(float)
    known = np.flatnonzero(np.isfinite(key))
    key = np.interp(np.arange(len(key)), known, key[known])
    a, b = near.bands(ours), near.bands(real)
    n = min(len(a), len(b), len(key))
    a, b = (np.maximum(x[:n], np.percentile(x[:n].max(1), 90) - 50) for x in (a, b))
    note = np.full(n, -1)
    for k, (on, off, _) in enumerate(score["notes"]):
        note[int(100 * on) + 8 : int(100 * off)] = k
    left = b - a
    left -= left.mean(1, keepdims=True)
    on = note >= 0
    return left[on], np.stack([key[:n], data["level"][:n], data["bright"][:n]], 1)[on], candidates(real, key[:n])[on], candidates(ours, key[:n])[on], note[on]


def main():
    import multiprocessing

    shared, played, *ids = sys.argv[1:]
    with multiprocessing.get_context("spawn").Pool(4) as pool:
        got = pool.map(one, [(Path(shared), Path(played), t) for t in ids])
    # Loudness and brightness less the take's own middle; the two parts of one tune stay in one half.
    tune = np.concatenate([[int(t[2:-1])] * len(g[0]) for t, g in zip(ids, got)])
    left = np.concatenate([g[0] for g in got])
    known = np.concatenate([g[1] - [70, *np.median(g[1][:, 1:], 0)] for g in got])
    asked = np.concatenate([g[2] for g in got])
    print("how far each moves: spread over all, from frame to frame, and how far ours is from the recording's (dB)")
    ours = np.concatenate([g[3] for g in got])
    for j, name in enumerate(NAMES):
        print(f"{name:6}{asked[:, j].std():7.2f}{np.median(np.abs(np.diff(asked[:, j]))):7.2f}{np.sqrt(((ours - asked)[:, j] ** 2).mean()):7.2f}{(ours - asked)[:, j].mean():7.2f}")
    half = tune % 2
    for test in (0, 1):
        a, b = half != test, half == test
        middle = left[a].mean(0)
        _, _, v = np.linalg.svd((left[a] - middle)[::3], full_matrices=False)
        first = (left - middle) @ v[0]
        size = lambda x: np.sqrt((x**2).mean())

        def fit(extra):
            x = np.concatenate([np.ones((len(left), 1)), known / [6, 6, 4], *extra], 1)
            w = np.linalg.solve(x[a].T @ x[a] + 10 * np.eye(x.shape[1]), x[a].T @ left[a])
            return left - x @ w

        plain = fit([])
        print(f"half {test}: left {size(left[b]):.2f} dB, after the three curves {size(plain[b]):.2f}")
        for name, c in [*zip(NAMES, asked.T), ("bound", first)]:
            c = (c - c[a].mean()) / c[a].std()
            rest = fit([c[:, None], (c * known[:, 0] / 6)[:, None]])
            print(f"  {name:6}{size(rest[b]):6.2f}  {1 - size(rest[b]) / size(plain[b]):6.1%}")


if __name__ == "__main__":
    main()
