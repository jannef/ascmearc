"""Tone and noise apart: is a network that reads as hissing too loud between the partials, or too weak on them? Told beside every verdict, deciding none.

    apart.py KIND NAME=CHECKPOINT-rest.pt...      on the processor, ../singer's Python; ROOT and LAST as `last.py`

The bar's noise (`../scratch.py`) is what lies between the partials *over the tone in the same band*, so weak partials read there as noise. Here each is less the recording's, in dB, the middle of all windows of held notes:
the kept songs' player, all of its takes kept out and every sixth one learned, one draw, calmed, each take as loud as the recording as a whole.
"""

import os
import sys
from multiprocessing import get_context
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE.parent / "curves")]
import scratch  # noqa: E402  its own `measure` first: ../singer has another of that name

sys.modules.pop("measure")
sys.path[:0] = [str(HERE.parent / d) for d in ("winds", "clarinet", "instruments", "singer")]
import calm  # noqa: E402
import numpy as np  # noqa: E402
import torch  # noqa: E402
import voice  # noqa: E402

torch.Tensor.cuda = torch.nn.Module.cuda = lambda self, *a, **k: self
load = torch.load
torch.load = lambda *a, **k: load(*a, **{**k, "map_location": "cpu"})
ROOT, LAST = Path(os.environ.get("ROOT", ".")), Path(os.environ.get("LAST", "last"))
BANDS = [(200, 1200), (1200, 3000), (3000, 6000)]
CUTS = [("under 350 Hz", 0, 65), ("350 Hz and over", 65, 200)]
CYCLES = 16


def where(take, folders):
    return next((f for f in folders if (f / "curves" / f"{take['id']}.npz").exists()), None)


def windows(sound, key, level):
    """[seconds, key, tone in each band, between in each band], dB, of windows of 16 cycles within held notes."""
    known = np.isfinite(key)
    loud = known & (level > np.percentile(level[known], 80) - 15)
    pitch = np.interp(np.arange(len(key)), np.flatnonzero(known), key[known])
    even, seconds, _ = scratch.along(sound, pitch)
    n, out = CYCLES * scratch.POINTS, []
    bins = np.arange(n // 2 + 1)
    near = bins % CYCLES
    tone, gap = (near <= 2) | (near >= 14), (near >= 4) & (near <= 12)
    for a in range(0, len(even) - n, n // 2):
        i, j = int(100 * seconds[a]), int(100 * seconds[a + n]) + 1
        if not loud[i:j].all() or np.ptp(pitch[i:j]) > 1.6:
            continue
        middle = np.interp(100 * seconds[a + n // 2], np.arange(len(pitch)), pitch)
        hertz = bins / CYCLES * 440 * 2 ** ((middle - 69) / 12)
        power = np.abs(np.fft.rfft(even[a : a + n] * np.hanning(n))) ** 2
        out.append([seconds[a + n // 2], middle] + [10 * np.log10(power[(hertz >= u) & (hertz < v) & m].sum() + 1e-20) for m in (tone, gap) for u, v in BANDS])
    return np.array(out).reshape(-1, 8)


def job(ask):
    name, checkpoint, take, folder = ask
    torch.set_num_threads(1)
    torch.set_grad_enabled(False)
    net, players, _ = calm.load(checkpoint)
    real = take["sound"].float() / 32767
    ours = voice.play(net, voice.given(calm.by_curve(take, folder), players), 1)
    n = min(len(real), len(ours))
    real, ours = real[:n], ours[:n]
    ours = ours * (real.square().mean() / ours.square().mean()).sqrt()
    curves = np.load(folder / "curves" / f"{take['id']}.npz")
    key, level = curves["key"].astype(float), curves["level"].astype(float)
    a, b = (windows(x.numpy().astype(float), key, level) for x in (real, ours))
    return [(name, w[1], *(b[abs(b[:, 0] - w[0]).argmin()][2:] - w[2:])) for w in a if len(b) and abs(b[:, 0] - w[0]).min() < 1e-6]


if __name__ == "__main__":
    import last

    kind, of = sys.argv[1], last.SOUND[sys.argv[1].removesuffix("-plain")]
    nets = dict(w.split("=") for w in sys.argv[2:])
    folders = [ROOT / f for f, *_ in [*of["music"], *of["notes"]]]
    every = {t["id"]: t for t in torch.load(LAST / "net" / f"{kind}.pt.0") if not t["id"].endswith(("-watched", "+loud")) and where(t, folders)}
    player = {every[i]["singer"] for i in of["song"].split()} or {t["singer"] for t in every.values()}
    mine = [t for t in every.values() if t["singer"] in player]
    takes = [t for t in mine if t["part"] == "train"][::6] + [t for t in mine if t["part"] != "train"]
    with get_context("spawn").Pool(4) as pool:
        got = sum(pool.imap_unordered(job, [(n, c, t, where(t, folders)) for n, c in nets.items() for t in takes]), [])
    for cut, low, high in CUTS:
        for name in nets:
            q = np.array([g[2:] for g in got if g[0] == name and low <= g[1] < high])
            if len(q) >= 10:
                x = np.median(q, 0)
                print(f"apart {name}, {cut}, {len(q)} windows: at {', '.join(f'{u / 1000:g}-{v / 1000:g}' for u, v in BANDS)} kHz tone {', '.join(f'{v:+.1f}' for v in x[:3])}, noise {', '.join(f'{v:+.1f}' for v in x[3:])}")
