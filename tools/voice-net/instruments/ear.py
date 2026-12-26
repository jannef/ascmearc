"""One phrase for the ear, each side a file: the recording, a, b, and c.

    ear.py PLAY PATCHES SHARED LIST TAKE FIRST LAST OUT NAME [--run RUN --seed 1] [--eq] [--noise FIT.json] [--takes D=FOLDER ...]

FIRST and LAST are breaths of `proof.py`. 48 kHz, one channel, -22 LUFS all, no hall. Ours stand in the player's tuning.
--noise adds a and b with the noise of `noise.py`; --takes whole takes that lie as FOLDER/TAKE.npy already (`voice.py`), as OURS_D. --eq adds a and b with the recording's mean spectrum laid on by one fixed filter. Each file is refused if its loudest tenth of a
second lies more than 16 dB over its middle one.
"""

import argparse
import csv
import json
import sys
import tempfile
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

sys.path.insert(0, str(Path(__file__).resolve().parent))
import proof  # noqa: E402
from proof import measure  # noqa: E402

RATE = 48000


def bursts(x):
    """dB of the loudest tenth of a second over the middle one of those that sound."""
    n = RATE // 10
    power = (x[: len(x) // n * n].reshape(-1, n) ** 2).mean(1)
    db = 10 * np.log10(power + 1e-12)
    return db.max() - np.median(db[db > db.max() - 40])


def save(path, x):
    from demo import loudness

    x = resample_poly(x, 160, 147)
    ramp = np.linspace(0, 1, RATE // 100)
    x[: len(ramp)] *= ramp
    x[-len(ramp) :] *= ramp[::-1]
    x *= 0.1 / np.abs(x).max()
    with tempfile.TemporaryDirectory() as folder:
        test = Path(folder) / "x.wav"
        wavfile.write(test, RATE, x.astype(np.float32))
        x *= 10 ** ((-22 - loudness(str(test))) / 20)
    over = bursts(x)
    peak = 20 * np.log10(np.abs(x).max())
    assert over <= 16 and peak < -0.2, f"{path}: {over:.1f} dB over its middle, peak {peak:.1f}"
    wavfile.write(path, RATE, np.round(x * 32767).astype(np.int16))
    print(f"{path.name}: {len(x) / RATE:.1f} s, peak {peak:.1f} dB, loudest tenth {over:.1f} dB over the middle")


def main():
    ask = argparse.ArgumentParser()
    for name in ("play", "patches", "shared", "list", "take", "first", "last", "out", "name"):
        ask.add_argument(name)
    ask.add_argument("--run")
    ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--eq", action="store_true")
    ask.add_argument("--stopped", action="store_true", help="c: see `performed`")
    ask.add_argument("--within", action="store_true", help="c: see `performed`")
    ask.add_argument("--noise")
    ask.add_argument("--takes", nargs="*", default=[])
    ask = ask.parse_args()
    shared, out = Path(ask.shared), Path(ask.out)
    out.mkdir(parents=True, exist_ok=True)
    row = next(r for r in csv.DictReader(open(ask.list)) if r["id"] == ask.take)
    score = json.loads((shared / "scores" / f"{ask.take}.json").read_text())
    parts, notes = proof.breaths(score)
    breath = [j for b in parts[int(ask.first) : int(ask.last) + 1] for j in b]
    if row["score"]:
        marks, _ = proof.printed.laid(proof.printed.of(row["score"]), [n[2] for n in notes])
    else:
        marks = [proof.printed.PLAIN if row["slurs"] else (False, *proof.printed.PLAIN[1:])] * len(notes)
    data = np.load(shared / "curves" / f"{ask.take}.npz")
    first, last = max(notes[breath[0]][0] - proof.LEAD, 0), min(notes[breath[-1]][1] + proof.TAIL, len(data["key"]))
    real = np.load(shared / "sound" / f"{ask.take}.npy").astype(float)[first * measure.HOP : last * measure.HOP]
    mine = [[a - first, b - first, k] for a, b, k in (notes[j] for j in breath)]
    level, bright = proof.measured(real, mine)
    from phrases import fill

    key = data["key"][first:last].astype(float)
    curves = np.stack([fill(key, ~np.isnan(key)), level, bright], 1)
    tuned = [[a, b, k + score["tuning"]] for a, b, k in mine]
    patch = f"{ask.patches}:{proof.PATCH[row['instrument']]}"
    sounds = {"REAL": real}
    with tempfile.TemporaryDirectory() as folder:
        wav = lambda side: Path(folder) / f"{side}.wav"
        proof.play(ask.play, patch, "section", proof.by_rule(tuned, [marks[j] for j in breath]), None, wav("a"))
        proof.by_curves(ask.play, patch, "solo", tuned, curves, wav("b"))
        sides = ["a", "b"]
        if ask.run:
            drawn = performed(ask.run, shared, ask.take, first, len(curves), ask.seed, ask.stopped, ask.within)
            drawn[:, 0] += score["tuning"]
            proof.by_curves(ask.play, patch, "solo", tuned, drawn, wav("c"))
            sides.append("c")
        for side in sides:
            sounds[f"OURS_{side}"] = proof.fit(measure.read(wav(side)), last - first)
    if ask.noise:
        import noise

        for side in sides:
            sounds[f"OURS_{side}_noise"] = noise.lay(sounds[f"OURS_{side}"], mine, *noise.of(ask.noise, row["instrument"]))
    for one in ask.takes:
        side, folder = one.split("=")
        sounds[f"OURS_{side}"] = np.load(Path(folder) / f"{ask.take}.npy").astype(float)[first * measure.HOP : last * measure.HOP]
    if ask.eq:
        for side in ("a", "b"):
            sounds[f"EXTRA_{side}_filtered"] = proof.equal(sounds[f"OURS_{side}"], real, mine)
    for side, x in sounds.items():
        save(out / f"{side}_{ask.name}.wav", x)


def performed(run, shared, take, first, count, seed, stopped=False, within=False):
    """The network's curves on the phrase's frames; silence where it does not play. With `stopped` a breath's first note begins as a
    stopped string does, within 40 cents of its pitch: a rule by hand, for the network scoops into it. With `within` the pitch goes at most 0.6 semitones past the notes about it: the players
    do so in 99 hundredths of the time, the network overshoots by up to three in joins."""
    import teach  # noqa: F401  (the players' names)
    from breath import DRAWS, stray
    from judge import frames, open_net, perform
    from phrases import load

    phrases = [p for p in load(shared, {"train", "val", "test"}) if p.id.split("#")[0] == take]
    net = open_net(run, phrases[0].score.shape[1], "cpu")
    out = np.tile([[np.nan, -45.0, 0.0]], (count, 1))
    # Breath by breath the truest of 16: single draws stray by semitones after long leaps.
    draws = [perform(net, phrases, 1000 * k + seed, 1.0, "cpu") for k in range(DRAWS)]
    for j, p in enumerate(phrases):
        x = min((d[j] for d in draws), key=lambda x: stray(p.notes, x))
        x, at = frames(x), round(100 * p.begin) - first
        if stopped:
            until = min(p.notes[0, 0] + 25, p.notes[0, 1])
            begin = np.arange(len(x)) < until
            x[begin, 0] = np.clip(x[begin, 0], p.notes[0, 2] - 0.4, p.notes[0, 2] + 0.4)
        if within:
            t = np.arange(len(x))
            n = np.clip(np.searchsorted(p.notes[:, 0], t, side="right") - 1, 0, len(p.notes) - 1)
            about = np.stack([p.notes[np.clip(n + k, 0, len(p.notes) - 1), 2] for k in (-1, 0, 1)])
            soft = lambda over: np.where(over > 0.4, 0.4 + 0.2 * np.tanh((over - 0.4) / 0.2) - over, 0)
            x[:, 0] += soft(x[:, 0] - about.max(0)) - soft(about.min(0) - x[:, 0])
        x[:, 1] = np.where(np.arange(len(x)) < p.notes[0, 0] - 4, -45, x[:, 1])
        low, high = max(at, 0), min(at + len(x), count)
        if high > low:
            out[low:high] = x[low - at : high - at]
    # Between the breaths the nearest pitch, or a note's ring and its first 30 ms would slide.
    known = np.flatnonzero(np.isfinite(out[:, 0]))
    after = np.searchsorted(known, np.arange(count)).clip(0, len(known) - 1)
    before = (after - 1).clip(0)
    near = np.where(np.abs(known[after] - np.arange(count)) <= np.abs(np.arange(count) - known[before]), known[after], known[before])
    out[:, 0] = out[near, 0]
    return out


if __name__ == "__main__":
    main()
