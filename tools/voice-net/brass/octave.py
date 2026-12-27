"""Labels put right: single notes whose pitch was read an octave or more off (README.md, "Wrong octaves"). On the processor.

    octave.py FOLDER OUT      FOLDER: curves, scores, sound, split.csv of a material; OUT: the same with the wrong notes' keys corrected in curves and scores, `octave.csv` with every change

A held note is doubtful where the partials between the multiples of its label are nearly as strong as those on them (it was read too high), or where the odd multiples are missing (read too low).
Its key is then the highest one of which every strong partial is a multiple. Where there is none, or it lies no whole octaves away (then the curve is broken), the note is silenced, in the curves and the sound, and leaves the score: no lesson.
"""

import csv
import json
import shutil
import sys
from pathlib import Path

import numpy as np

RATE, SIZE, LONG = 44100, 1 << 18, 0.3  # seconds: shorter ones follow the held note they hang on to
hertz = lambda key: 440 * 2 ** ((key - 69) / 12)


def spectrum(sound, a, b):
    u = np.asarray(sound[int((a + 0.3 * (b - a)) * RATE) : int((a + 0.7 * (b - a)) * RATE)], float)
    return np.abs(np.fft.rfft(u * np.hanning(len(u)), SIZE)) ** 2


def doubtful(power, key):
    at = lambda h: power[int(h * hertz(key) * 0.985 / RATE * SIZE) : int(h * hertz(key) * 1.015 / RATE * SIZE) + 2].max()
    on, between = [at(h) for h in range(1, 7)], [at(h + 0.5) for h in range(1, 6)]
    return sum(between) > 0.1 * sum(on) or sum(on[::2]) < 10**-2.2 * sum(on[1::2])


def true_key(power):
    """The highest key, of 24 to 100, whose multiples are all partials within 26 dB of the strongest; None: there is none."""
    peaks, rest = [], power.copy()
    rest[: int(28 / RATE * SIZE)] = 0
    top = rest.max()
    while len(peaks) < 14 and rest.max() > top * 10**-2.6:
        p = rest.argmax()
        peaks.append(p * RATE / SIZE)
        rest[int(p * 0.985) : int(p * 1.015) + 2] = 0
    if len(peaks) == 1:
        return float(69 + 12 * np.log2(peaks[0] / 440))  # a high, nearly pure tone
    keys = np.arange(24, 100, 0.02)
    times = np.array(peaks)[:, None] / hertz(keys)
    whole = np.maximum(np.round(times), 1)
    off = np.abs(12 * np.log2(times / whole))
    fits = np.flatnonzero((off < 0.25).all(0) & (whole.max(0) <= 20))
    if not len(fits):
        return None
    near = fits[keys[fits] > keys[fits[-1]] - 0.5]
    return float(keys[near[off[:, near].max(0).argmin()]])


def main(folder, out):
    folder, out = Path(folder), Path(out)
    for what in ("curves", "scores", "sound"):
        (out / what).mkdir(parents=True, exist_ok=True)
    shutil.copy(folder / "split.csv", out / "split.csv")
    changes, held = [], 0
    for row in csv.DictReader(open(folder / "split.csv")):
        name = row["id"]
        try:
            score, data = json.loads((folder / "scores" / f"{name}.json").read_text()), dict(np.load(folder / "curves" / f"{name}.npz"))
            sound = np.load(folder / "sound" / f"{name}.npy", mmap_mode="r")
        except FileNotFoundError:
            continue
        key, shift = data["key"].astype(float), {}
        for j, (a, b, *_) in enumerate(score["notes"]):
            heard = key[int(100 * (a + 0.3 * (b - a))) : int(100 * (a + 0.7 * (b - a)))]
            if b - a < LONG or not np.isfinite(heard).any():
                continue
            held, read, power = held + 1, float(np.nanmedian(heard)), spectrum(sound, a, b)
            if doubtful(power, read):
                true = true_key(power)
                if true is None or abs(true - read) > 0.6:
                    by = 0 if true is None else round(true - read)
                    shift[j] = by if by and by % 12 == 0 else None
                    changes.append([name, row.get("section", ""), row.get("part", ""), a, b, round(read, 2), "" if true is None else round(true, 2), shift[j] if shift[j] is not None else "out"])
        for j in list(shift):  # a short piece of the same tone, just before or after, was read as it was
            for i in (j - 1, j + 1):
                if 0 <= i < len(score["notes"]) and i not in shift:
                    (a, b, k, *_), (c, d, m, *_) = score["notes"][i], score["notes"][j]
                    if b - a < LONG and max(a, c) - min(b, d) < 0.03 and abs(k - m) <= 1:
                        shift[i] = shift[j]
        loud = np.array(sound) if None in shift.values() else None
        for j, by in shift.items():
            a, b = (int(round(100 * t)) for t in score["notes"][j][:2])
            key[a:b] = key[a:b] + by if by is not None else np.nan
            if by is None:
                data["level"] = data["level"].copy()
                data["level"][a:b] = -99
                loud[a * RATE // 100 : b * RATE // 100] = 0
            else:
                score["notes"][j][2] += by
        score["notes"] = [n for j, n in enumerate(score["notes"]) if shift.get(j, 0) is not None]
        link = out / "sound" / f"{name}.npy"
        link.unlink(missing_ok=True)
        if loud is None:
            link.symlink_to((folder / "sound" / f"{name}.npy").resolve())
        else:
            np.save(link, loud)
        data["key"] = key.astype(data["key"].dtype)
        np.savez(out / "curves" / f"{name}.npz", **data)
        (out / "scores" / f"{name}.json").write_text(json.dumps(score))
    with open(out / "octave.csv", "w") as file:
        csv.writer(file).writerows([["id", "section", "part", "from", "to", "read", "true", "by"], *changes])
    print(folder, held, "held notes,", len(changes), "wrong,", sum(c[-1] == "out" for c in changes), "of them left out")


if __name__ == "__main__":
    main(*sys.argv[1:])
