"""The first question: the same breaths by our instrument's own rules (a) and by the player's curves (b), beside the recording.

    proof.py PLAY PATCHES SHARED LIST OUT INSTRUMENT [--like ID] [--jobs 6]
    proof.py table OUT/result.json [ID ...]        the table again, without the takes named

OUT/<breath>.<side>.wav and OUT/result.csv; README.md says what the measures are and what counts.
"""

import argparse
import csv
import json
import multiprocessing
import subprocess
import sys
import warnings
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import firwin2, fftconvolve

sys.path.insert(0, str(Path(__file__).resolve().parent))
import near  # noqa: E402
from near import measure, moves, scratch  # noqa: E402

import marks as printed  # noqa: E402

warnings.filterwarnings("ignore", category=wavfile.WavFileWarning)
PATCH = {"violin": "violins", "viola": "violas", "cello": "cellos", "bass": "basses", "clarinet": "clarinet"}
RANGE = {"violin": (180, 3500), "viola": (120, 2000), "cello": (60, 1100), "bass": (28, 420), "clarinet": (120, 1800)}  # Hz
LEAD, TAIL = 20, 30  # frames of the recording before and after a breath
GATE = 23 / 25


def breaths(score, most=2000):
    """The notes' numbers, parted at rests; long ones cut at the longest note about the middle."""
    least = score.get("least", 300)
    notes = [[round(100 * a), round(100 * b), k] for a, b, k in score["notes"]]
    out = [[0]]
    for k in range(1, len(notes)):
        if notes[k][0] - notes[k - 1][1] >= 15:
            out.append([])
        out[-1].append(k)
    while long := [b for b in out if notes[b[-1]][1] - notes[b[0]][0] > most]:
        for b in long:
            half = (notes[b[0]][0] + notes[b[-1]][1]) / 2
            cut = 1 + int(np.argmin([abs(notes[k][0] - half) for k in b[1:]]))
            at = out.index(b)
            out[at : at + 1] = [b[:cut], b[cut:]]
    return [b for b in out if notes[b[-1]][1] - notes[b[0]][0] >= least], notes


def by_rule(notes, marks):
    """What the game would send its player, at the recording's note times."""
    lines = []
    for k, (on, off, key) in enumerate(notes):
        slurred, start, end = marks[k]
        joined = k + 1 < len(notes) and notes[k + 1][0] - off < 15
        length = (notes[k + 1][0] if joined else off) - on
        end = max(end, -30.0)
        lines.append(f"{on / 100:.3f},{(on + length * (1 if slurred and joined else GATE)) / 100:.3f},{key},{start:.2f},{end:.2f}")
    return "\n".join(lines) + "\n"


def curves_text(x):
    return "\n".join(f"{k / 100:.2f},{a:.4f},{b:.3f},{c:.3f}" for k, (a, b, c) in enumerate(x)) + "\n"


def measured(x, notes, singer_key=None):
    """key, level, bright of a sound a hundredth of a second, brightness by its middle, gaps drawn over."""
    from phrases import fill

    level, bright = measure.level_and_bright(x)
    on = np.zeros(len(level), bool)
    for a, b, _ in notes:
        on[a:b] = True
    level = level - np.median(level[on])
    heard = level > -22
    bright = bright - np.median(bright[on & heard])
    return np.maximum(level, -45), fill(bright, heard)


def play(tool, patch, how, notes, curves, wav):
    wav.with_suffix(".notes").write_text(notes)
    words = [tool, patch, how, wav.with_suffix(".notes"), wav]
    if curves is not None:
        wav.with_suffix(".csv").write_text(curves_text(curves))
        words.append(wav.with_suffix(".csv"))
    done = subprocess.run([str(w) for w in words], capture_output=True, text=True)
    if done.returncode:
        raise RuntimeError(done.stderr[:400])


def by_curves(tool, patch, how, notes, curves, wav, ring=True):
    """Plays the curves; what the patch's own partials and filters add to loudness and brightness is asked for less, twice."""
    asked = curves.copy()
    asked[:, 2] = np.clip(asked[:, 2], -15, 15)
    for turn in range(3):
        play(tool, patch, how, "".join(f"{a / 100},{b / 100},{k},0\n" for a, b, k in (notes if ring else notes[:1])), asked, wav)
        if turn == 2:
            return
        level, bright = measured(fit(measure.read(wav), len(curves)), notes)
        # What a patch adds is slow. Frame by frame, and switched off under -25 dB, this once doubled every quick wobble and stepped by
        # some dB from one hundredth to the next, most on soft high notes (2026-12-26).
        heard = np.clip((curves[:, 1] + 35) / 10, 0, 1) * np.clip((level + 40) / 10, 0, 1)
        asked[:, 1] += slow(np.clip(curves[:, 1] - level, -8, 8), heard)
        asked[:, 2] = np.clip(asked[:, 2] + slow(np.clip(curves[:, 2] - bright, -8, 8), heard), -20, 20)


def slow(x, weight, wide=41):
    """The running mean of x by weight over 0.4 s, fading to nothing where there is none."""
    bell = np.hanning(wide + 2)[1:-1]
    bell /= bell.sum()
    return np.convolve(x * weight, bell, "same") / (np.convolve(weight, bell, "same") + 0.05)


def fit(x, frames):
    n = frames * measure.HOP
    return np.pad(x, (0, max(0, n - len(x))))[:n]


def equal(ours, real, notes):
    """Ours through one fixed filter that gives it the recording's mean spectrum (third octaves, 30 dB at most)."""
    n = 4096
    on = np.concatenate([np.arange(a, b) for a, b, _ in notes])
    of = lambda x: (np.abs(np.fft.rfft(measure.frames(x, n)[np.minimum(on, len(x) // measure.HOP - 1)] * np.hanning(n))) ** 2).mean(0)
    f = np.fft.rfftfreq(n, 1 / measure.RATE)
    a, b = of(ours), of(real)
    points = np.geomspace(100, 14000, 30)
    db = [10 * np.log10(b[w].sum() / a[w].sum()) for p in points for w in [(f > p * 0.87) & (f < p * 1.15)]]
    db = np.clip(np.array(db) - np.median(db), -30, 30)
    gain = 10 ** (np.interp(np.log(np.maximum(f, 1)), np.log(points), db) / 20)
    return fftconvolve(ours, firwin2(2049, f / f[-1], gain), "same")


def write(path, x):
    wavfile.write(path, measure.RATE, x.astype(np.float32))


def job(args):
    ask, row, score, k, breath, notes, marks = args
    try:
        return one(ask, row, score, k, breath, notes, marks)
    except Exception as e:
        return f"{row['id']}#{k}: {type(e).__name__} {e}"


def one(ask, row, score, k, breath, notes, marks):
    instrument = row["instrument"]
    patch = f"{ask.patches}:{PATCH[instrument]}"
    data = np.load(ask.shared / "curves" / f"{row['id']}.npz")
    first = max(notes[breath[0]][0] - LEAD, 0)
    last = min(notes[breath[-1]][1] + TAIL, len(data["key"]))
    real = np.load(ask.shared / "sound" / f"{row['id']}.npy").astype(float)[first * measure.HOP : last * measure.HOP]
    mine = [[a - first, b - first, key] for a, b, key in (notes[j] for j in breath)]
    from phrases import fill

    key = data["key"][first:last].astype(float) - score["tuning"]
    key = fill(key, ~np.isnan(key))
    level, bright = measured(real, mine)
    curves = np.stack([key, level, bright], 1)
    name = str(ask.out / f"{row['id']}_{k}")
    write(f"{name}.real.wav", real)
    sides = {"real": real}
    play(ask.play, patch, "section", by_rule(mine, [marks[j] for j in breath]), None, Path(f"{name}.a.wav"))
    play(ask.play, patch, "solo", by_rule(mine, [marks[j] for j in breath]), None, Path(f"{name}.a1.wav"))
    by_curves(ask.play, patch, "solo", mine, curves, Path(f"{name}.b.wav"))
    by_curves(ask.play, patch, "solo", mine, curves, Path(f"{name}.b1.wav"), ring=False)
    for side in ("a", "a1", "b", "b1"):
        sides[side] = fit(measure.read(f"{name}.{side}.wav"), last - first)
    for side in ("a", "b"):
        sides[f"{side}+eq"] = equal(sides[side], real, mine)
        write(f"{name}.{side}+eq.wav", sides[side + "+eq"])
    scratch.LOWEST, scratch.HIGHEST = RANGE[instrument]
    quiet = near.noise(f"{name}.real.wav", mine)
    out = {}
    for side, x in sides.items():
        level, bright = measured(x, mine)
        if side == "real":
            pitch = key
        else:
            import takes

            pitch, _ = takes.pitch(x, measure.level_and_bright(x)[0], instrument)
            now = np.interp(np.arange(len(pitch)), [n[0] for n in mine], [n[2] for n in mine])
            pitch = fill(pitch, ~np.isnan(pitch) & (np.abs(pitch - now) < 14))
        out[side] = {
            "moves": {n: [float(v) for v in vs] for n, vs in moves.of(mine, np.stack([pitch, level, bright], 1)).items()},
            "starts": near.starts(x, mine),
            **near.colour(x, real, mine),
            "noise": (np.array(near.noise(f"{name}.{side}.wav", mine)) - quiet).tolist(),
        }
    return {"id": f"{row['id']}#{k}", "seconds": (last - first) / 100, "sides": out}


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("play", type=Path)
    ask.add_argument("patches")
    ask.add_argument("shared", type=Path)
    ask.add_argument("list", type=Path)
    ask.add_argument("out", type=Path)
    ask.add_argument("instrument")
    ask.add_argument("--like", default="")
    ask.add_argument("--jobs", type=int, default=6)
    ask = ask.parse_args()
    ask.out.mkdir(parents=True, exist_ok=True)
    todo = []
    for row in csv.DictReader(open(ask.list)):
        path = ask.shared / "scores" / f"{row['id']}.json"
        if row["instrument"] != ask.instrument or ask.like not in row["id"] or not path.exists():
            continue
        score = json.loads(path.read_text())
        parts, notes = breaths(score)
        keys = [n[2] for n in notes]
        if row["score"]:
            marks, found = printed.laid(printed.of(row["score"]), keys)
            print(f"{row['id']}: {found:.0%} of the notes found in print, {sum(m[0] for m in marks)} slurred, {len(parts)} breaths")
        else:
            marks = [printed.PLAIN if row["slurs"] else (False, *printed.PLAIN[1:])] * len(notes)
        todo += [(ask, row, score, k, b, notes, marks) for k, b in enumerate(parts)]
    with multiprocessing.get_context("spawn").Pool(ask.jobs) as pool:
        done = pool.map(job, todo, 1)
    for bad in (d for d in done if isinstance(d, str)):
        print("FAILED", bad, file=sys.stderr)
    done = [d for d in done if not isinstance(d, str)]
    (ask.out / "result.json").write_text(json.dumps(done))
    table(done)


def table(done):
    sides = ["a", "a1", "b", "b1", "a+eq", "b+eq"]
    crowds = {s: (near.crowd([d["sides"][s]["moves"] for d in done]), near.crowd([d["sides"][s]["starts"] for d in done])) for s in ["real", *sides]}
    # Other real breaths: every second one against the rest.
    halves = [near.distance(*(near.crowd([d["sides"]["real"][kind] for d in done[k::2]]) for k in (0, 1)))[0] for kind in ("moves", "starts")]
    print(f"{len(done)} breaths, {sum(d['seconds'] for d in done):.0f} s\n{'':26}{'real, half/half':>16}" + "".join(f"{s:>9}" for s in sides))
    far = {s: [near.distance(crowds[s][k], crowds["real"][k]) for k in (0, 1)] for s in sides}
    for k, name in enumerate(("1 movement", "2 starts")):
        print(f"{name:26}{halves[k]:16.3f}" + "".join(f"{far[s][k][0]:9.3f}" for s in sides))
    for name in ("colour in time", "colour at rest", "all"):
        of = {s: np.array([d["sides"][s][name] for d in done]) for s in sides}
        print(f"{name:26}{'':16}" + "".join(f"{np.median(of[s]):9.2f}" for s in sides) + f"   b under a in {np.mean(of['b'] < of['a']):.0%}, a+eq under b in {np.mean(of['a+eq'] < of['b']):.0%}")
    for j, name in enumerate(f"noise {w} {b}" for w in ("held", "change") for b in ("0.2-1.2", "1.2-3", "3-6")):
        print(f"{name:26}{'':16}" + "".join(f"{np.nanmedian([d['sides'][s]['noise'][j] for d in done]):9.1f}" for s in sides))
    print("\neach distance; the middle values")
    for k in (0, 1):
        for name in far["a"][k][1]:
            print(f"{name:26}{np.median(crowds['real'][k][name]):16.1f}" + "".join(f"{far[s][k][1].get(name, np.nan):9.2f}" for s in sides) + "   " + "".join(f"{np.median(crowds[s][k][name]) if len(crowds[s][k][name]) else np.nan:9.1f}" for s in sides))


if __name__ == "__main__":
    if sys.argv[1] == "table":
        table([d for d in json.loads(Path(sys.argv[2]).read_text()) if d["id"].split("#")[0] not in sys.argv[3:]])
    else:
        main()
