"""Whole takes played by `voice.py`, measured breath by breath as `proof.py` measured a and b, and beside those.

    hear.py PROOF_OUT SHARED LIST INSTRUMENT NAME=FOLDER... -- ID... [each]

In a folder's place `-`: the breaths `<breath>.NAME.wav` that lie in PROOF_OUT already (`noise.py`).
"""

import csv
import json
import multiprocessing
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import near  # noqa: E402
import proof  # noqa: E402
from near import measure, moves, scratch  # noqa: E402

POISSON = [3.0, 4.74, 6.3, 7.75, 9.15, 10.51, 11.84, 13.15, 14.43, 15.71, 16.96]


def jumps(x, notes):
    """The voice's fourth condition: (jumps, seconds) in held notes."""
    n = 1024
    power = np.abs(np.fft.rfft(measure.frames(x, n) * np.hanning(n))) ** 2
    f = np.fft.rfftfreq(n, 1 / measure.RATE)
    d = np.stack([10 * np.log10(power[:, (f >= a) & (f < b)].mean(1) + 1e-6 * power.mean(1) + 1e-14) for a, b in ((5000, 8000), (8000, 14000))], 1)
    hits = seconds = 0
    for a, b, _ in notes:
        a, b = int(a) + 20, min(int(b), len(d)) - 20
        if b - a < 34:
            continue
        seconds, last = seconds + (b - a) / 100, -99
        for t in range(a + 17, b - 17):
            if np.abs(d[t + 2 : t + 17].mean(0) - d[t - 17 : t - 2].mean(0)).max() >= 8 and t - last > 30:
                hits, last = hits + 1, t
    return hits, seconds


def one(job):
    out, shared, instrument, breath, folders = job
    take, k = breath["id"].split("#")
    score = json.loads((shared / "scores" / f"{take}.json").read_text())
    parts, notes = proof.breaths(score)
    part = parts[int(k)]
    data = np.load(shared / "curves" / f"{take}.npz")
    first, last = max(notes[part[0]][0] - proof.LEAD, 0), min(notes[part[-1]][1] + proof.TAIL, len(data["key"]))
    mine = [[a - first, b - first, key] for a, b, key in (notes[j] for j in part)]
    real = np.load(shared / "sound" / f"{take}.npy").astype(float)[first * measure.HOP : last * measure.HOP]
    scratch.LOWEST, scratch.HIGHEST = {"violin": (180, 3500), "clarinet": (120, 1800)}[instrument]
    import takes
    from phrases import fill

    quiet = near.noise(out / f"{take}_{k}.real.wav", mine)
    held = {"real": jumps(real, mine)}
    for side in ("a", "b"):
        held[side] = jumps(proof.fit(measure.read(out / f"{take}_{k}.{side}.wav"), last - first), mine)
    for name, folder in folders:
        wav = out / f"{take}_{k}.{name}.wav"
        if folder != "-":
            proof.write(wav, np.load(Path(folder) / f"{take}.npy").astype(float)[first * measure.HOP : last * measure.HOP])
        x = proof.fit(measure.read(wav).astype(float), last - first)
        level, bright = proof.measured(x, mine)
        pitch, _ = takes.pitch(x, measure.level_and_bright(x)[0], instrument)
        now = np.interp(np.arange(len(pitch)), [n[0] for n in mine], [n[2] for n in mine])
        pitch = fill(pitch, ~np.isnan(pitch) & (np.abs(pitch - now) < 14)) - (score["tuning"] if folder != "-" else 0)
        breath["sides"][name] = {
            "moves": {n: [float(v) for v in vs] for n, vs in moves.of(mine, np.stack([pitch, level, bright], 1)).items()},
            "starts": near.starts(x, mine), **near.colour(x, real, mine), "noise": (np.array(near.noise(wav, mine)) - quiet).tolist()}
        held[name] = jumps(x, mine)
    breath["jumps"] = held
    return breath


def main():
    cut = sys.argv.index("--")
    out, shared, listing, instrument = sys.argv[1:5]
    folders, ids = [w.split("=") for w in sys.argv[5:cut]], [w for w in sys.argv[cut + 1 :] if w != "each"]
    assert any(r["instrument"] == instrument for r in csv.DictReader(open(listing)))
    done = [d for d in json.loads((Path(out) / "result.json").read_text()) if d["id"].split("#")[0] in ids]
    with multiprocessing.get_context("spawn").Pool(6) as pool:
        done = pool.map(one, [(Path(out), Path(shared), instrument, d, folders) for d in done], 1)
    sides = ["a", "b", "b+eq", *(n for n, _ in folders)]
    print(f"{len(done)} breaths, {sum(d['seconds'] for d in done):.0f} s of {', '.join(ids)}\n{'':18}" + "".join(f"{s:>10}" for s in sides))
    row = lambda name, values, form="10.2f": print(f"{name:18}" + "".join(f"{v:{form}}" for v in values))
    for kind, name in (("moves", "1 movement"), ("starts", "2 starts")):
        crowds = {s: near.crowd([d["sides"][s][kind] for d in done]) for s in ["real", *sides]}
        row(name, [near.distance(crowds[s], crowds["real"])[0] if any(len(v) >= 8 for v in crowds["real"].values()) else np.nan for s in sides])
        if "each" in sys.argv:
            halves = [near.crowd([d["sides"]["real"][kind] for d in done[k::2]]) for k in (0, 1)]
            far = {s: near.distance(crowds[s], crowds["real"])[1] for s in sides} | {"half": near.distance(*halves)[1]}
            for what in far["a"]:
                row("  " + what[:16], [far[s].get(what, np.nan) for s in [*sides, "half"]])
    for name in ("colour in time", "colour at rest", "all"):
        row(name, [np.median([d["sides"][s][name] for d in done]) for s in sides])
    for j, name in enumerate(f"noise {w} {b}" for w in ("held", "change") for b in ("0.2-1.2", "1.2-3", "3-6")):
        row(name, [np.nanmedian([d["sides"][s]["noise"][j] for d in done]) for s in sides], "10.1f")
    row("noise, mean miss", [np.mean([abs(np.nanmedian([d["sides"][s]["noise"][j] for d in done])) for j in range(6)]) for s in sides], "10.2f")
    count = lambda s: np.sum([d["jumps"].get(s, (0, 0)) for d in done], 0)
    hits, seconds = count("real")
    most = max(2 * hits, POISSON[int(hits)] if hits < len(POISSON) else 0) if seconds else 0
    print(f"jumps in {seconds:.0f} s: recording {hits:.0f}, most allowed {most:.1f}; " + ", ".join(f"{s} {count(s)[0]:.0f}" for s in sides if s != "b+eq"))


if __name__ == "__main__":
    main()
