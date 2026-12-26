"""Where a held note's tremble comes from: takes played again with one thing at a time taken away (README.md).

    tremble.py play CHECKPOINT MATERIAL SHARED OUT ID...                 OUT/<way>/<ID>.npy and the asked pitch; needs ../singer's Python and a graphics card
    tremble.py tell SHARED OUT ID...                        the middle tremble of each way, beside the recordings'; needs ../curves' Python
"""

import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "instruments")]

WAYS = {  # pitch smoothed over (ms), loudness and brightness, whether the frames' own chance and the breath are there
    "as_it_is": (0, 0, True, True), "pitch_20": (20, 0, True, True), "pitch_50": (50, 0, True, True), "pitch_200": (200, 0, True, True),
    "loud_bright_50": (0, 50, True, True), "no_chance": (0, 0, False, True), "no_breath": (0, 0, True, False),
    "pitch_50_no_chance": (50, 0, False, True), "pitch_50_no_breath": (50, 0, True, False), "no_chance_no_breath": (0, 0, False, False), "loud_bright_50_no_chance": (0, 50, False, True),
    "breath_alone": (200, 50, False, True), "nothing": (200, 50, False, False),
}
# The cures: what turns the partials is the filters' own unrest, so let their phases (their strengths as they were), or the whole tone's filters, go slowly.
CURES = {f"{kind}_{ms}": (kind, ms) for kind in ("phase", "tone") for ms in (15, 25, 50, 100)} | {f"held_{kind}_{ms}": (kind, -ms) for kind in ("phase", "tone") for ms in (50, 100, 150)} | {"chance_half": ("chance", 0.5), "curve": ("curve", 0), "curve_held_tone_150": ("curve", -150)}
STILL = {"calm": [[0, 0], [127, 0]], "breath": [[0, 0], [127, 0]], "lift": [[0, 0], [127, 0]]}


def smooth(x, ms):
    """By a Hann bell as wide as `ms` at half its height; the ends held."""
    import torch

    n = round(ms / 5)
    if n < 1:
        return x
    bell = torch.hann_window(2 * n + 1, periodic=False, dtype=x.dtype)
    x = torch.nn.functional.pad(x[None, None], (n, n), mode="replicate")
    return torch.nn.functional.conv1d(x, (bell / bell.sum())[None, None])[0, 0]


def play(checkpoint, listing, shared, out, ids):
    import torch
    import voice as v
    from calm import by_curve, calm

    torch.cuda.set_per_process_memory_fraction(0.24)
    voice, singers, _ = v.load(checkpoint)
    for take in (t for t in torch.load(f"{listing}.0") if t["id"] in ids):
        for name, (pitch, loud, chance, breath) in WAYS.items():
            now = take | {"f0": torch.exp(smooth(torch.log(take["f0"].double()), pitch)), "level": smooth(take["level"], loud), "bright": smooth(take["bright"], loud)}
            voice.beyond, voice.breath = None if chance else STILL, 0.0 if breath else -100.0
            (out / name).mkdir(parents=True, exist_ok=True)
            np.save(out / name / f"{take['id']}.npy", v.play(voice, v.given(now, singers), 1).cpu().numpy())
            np.save(out / name / f"{take['id']}.f0.npy", now["f0"].numpy())
        voice.breath, voice.beyond = 0.0, None
        for name, (kind, much) in CURES.items():
            now = take
            if kind == "curve":
                now = by_curve(take, shared)
                if much:
                    voice.net.filters = calm(voice.net, "tone", much)
            elif kind == "chance":
                voice.beyond = STILL | {"calm": [[0, much], [127, much]]}
            else:
                voice.net.filters = calm(voice.net, kind, much)
            (out / name).mkdir(parents=True, exist_ok=True)
            np.save(out / name / f"{take['id']}.npy", v.play(voice, v.given(now, singers), 1).cpu().numpy())
            voice.beyond = None
            np.save(out / name / f"{take['id']}.f0.npy", now["f0"].numpy())
            voice.net.__dict__.pop("filters", None)
        print(take["id"], "played", flush=True)


def one(job):
    import near
    import proof
    import takes
    from near import measure, moves
    from phrases import fill

    shared, out, take = job
    score = json.loads((shared / "scores" / f"{take}.json").read_text())
    parts, notes = proof.breaths(score)
    got = {}
    way = {name: np.load(out / name / f"{take}.npy").astype(float) for name in (*WAYS, *CURES)} | {"recording": np.load(shared / "sound" / f"{take}.npy").astype(float)}
    for name, x in way.items():
        level, bright = measure.level_and_bright(x)
        key, _ = takes.pitch(x, level, "clarinet")
        keys = {name: key}
        if name.startswith(("as", "pitch", "curve")) and "no" not in name:
            f0 = np.load(out / name / f"{take}.f0.npy")
            keys["asked: " + name] = np.interp(np.arange(len(key)) * 441 / 220, np.arange(len(f0)), 69 + 12 * np.log2(f0 / 440))
        for what, k in keys.items():
            k = k[: len(level)]
            curves = np.stack([fill(k, ~np.isnan(k)) - score["tuning"], level[: len(k)], bright[: len(k)]], 1)
            got[what] = [moves.of([notes[j] for j in p], curves) for p in parts]
    return got


def tell(shared, out, ids):
    import multiprocessing

    import near

    with multiprocessing.get_context("spawn").Pool(4) as pool:
        got = pool.map(one, [(shared, out, t) for t in ids])
    crowd = {name: near.crowd([b for g in got for b in g[name]]) for name in got[0]}
    real = crowd["recording"]["tremble"]
    print(f"{len(real)} held notes; tremble in cents, quarter, middle, three quarters; how much of what is over the recordings' middle is gone; its distance; the vibrato's depth")
    over = np.median(crowd["as_it_is"]["tremble"]) - np.median(real)
    for name, c in crowd.items():
        t = c["tremble"]
        far = near.distance(c, crowd["recording"])[1]
        print(f"{name:28}{np.percentile(t, 25):7.2f}{np.median(t):7.2f}{np.percentile(t, 75):7.2f}{(1 - (np.median(t) - np.median(real)) / over):9.0%}{far['tremble']:8.2f}{np.median(c['vibrato depth']):8.2f}{np.mean(list(far.values())):8.2f}")
    far = {name: near.distance(crowd[name], crowd["recording"])[1] for name in ("as_it_is", *CURES)}
    print("each distance:", *far)
    for what in far["as_it_is"]:
        print(f"{what:20}" + "".join(f"{f[what]:7.2f}" for f in far.values()))


if __name__ == "__main__":
    if sys.argv[1] == "play":
        play(sys.argv[2], sys.argv[3], sys.argv[4], Path(sys.argv[5]), sys.argv[6:])
    else:
        tell(Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4:])
