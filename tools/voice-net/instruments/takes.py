"""The recordings as `../FORMAT.md` has them: curves, scores, split.csv.

    takes.py LIST OUT [--jobs 6]

LIST is the training folder's private table (csv): id, instrument (violin, clarinet), file, channel, player, piece, manner,
notes (csv), from, to (seconds, empty: all), score (MusicXML, or empty), part. The notes' csv has a head with onset or start_sec,
offset or end_sec, midi or pitch, and either , or ; between; one without a head is onset first and length last, its keys then heard.
"""

import argparse
import csv
import json
import multiprocessing
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "curves"))
import measure  # noqa: E402

REACH = {"violin": (185, 3600), "viola": (122, 1900), "cello": (61, 1050), "bass": (29, 400), "clarinet": (120, 1800), "oboe": (220, 1800)}


def sound(row):
    from scipy.io import wavfile
    from scipy.signal import butter, resample_poly, sosfiltfilt

    rate, x = wavfile.read(row["file"])
    x = x.astype(np.float64) / (1.0 if x.dtype.kind == "f" else float(np.iinfo(x.dtype).max))
    if x.ndim > 1:
        x = x[:, int(row["channel"] or 0)]
    if row["from"]:
        x = x[int(float(row["from"]) * rate) : int(float(row["to"]) * rate)]
    if rate != measure.RATE:
        g = np.gcd(rate, measure.RATE)
        x = resample_poly(x, measure.RATE // g, rate // g)
    # The room's rumble is no note.
    return sosfiltfilt(butter(4, 90, "high", fs=measure.RATE, output="sos"), x)


def pitch(x, level, instrument):
    """`measure.pitch` at four times the rate: at 3 kHz a sample of 44.1 kHz is over a semitone."""
    from scipy.signal import resample_poly

    many = 4
    was = measure.RATE, measure.HOP
    measure.RATE, measure.HOP = measure.RATE * many, measure.HOP * many
    try:
        key, harm = measure.pitch(resample_poly(x, many, 1), level, *REACH[instrument])
    finally:
        measure.RATE, measure.HOP = was
    return key, harm


def written(path):
    text = Path(path).read_text(encoding="utf-8-sig").strip().splitlines()
    mark = ";" if ";" in text[0] else ","
    rows = list(csv.reader(text, delimiter=mark))
    if rows[0][0][0].isdigit():
        return [[float(r[0]), float(r[0]) + float(r[-1]), None] for r in rows]
    of = {name: k for k, name in enumerate(rows[0])}
    pick = lambda *names: next(of[n] for n in names if n in of)
    on, off, key = pick("onset", "start_sec"), pick("offset", "end_sec"), pick("midi", "pitch")
    return [[float(r[on]), float(r[off]), int(float(r[key]))] for r in rows[1:]]


def tidy_notes(notes, key, harm, first):
    """[on, off, key] in frames, one at a time: what sounds with another is left out, a joined note begins where the pitch has gone
    half the step."""
    notes = sorted([[100 * (a - first), 100 * (b - first), k] for a, b, k in notes])
    notes = [n for n in notes if n[0] >= 0 and n[1] <= len(key) and n[1] - n[0] > 3]
    alone = []
    for k, n in enumerate(notes):
        with_ = max((min(n[1], m[1]) - max(n[0], m[0]) for j, m in enumerate(notes) if j != k), default=0)
        inner = slice(int(n[0] + 2), int(n[1]))
        heard = key[inner][~np.isnan(key[inner])]
        if n[2] is None:
            n[2] = int(round(np.median(heard))) if len(heard) else -1
        near = len(heard) and np.mean(np.abs(heard - n[2]) < 1.5)
        if with_ < 6 and near and near > 0.6 and len(heard) > 0.6 * (n[1] - n[0]) and np.median(harm[inner]) > 0.8:
            alone.append(n)
    for a, b in zip(alone, alone[1:]):
        if b[0] - a[1] > 5:
            continue
        if a[2] != b[2]:
            low, high = int(max(a[0] + 2, b[0] - 8)), int(min(b[1] - 2, b[0] + 9))
            past = np.flatnonzero((key[low:high] - (a[2] + b[2]) / 2) * np.sign(b[2] - a[2]) > 0)
            if len(past):
                b[0] = low + past[0]
        a[1] = b[0]
    return [[round(a), round(b), k] for a, b, k in alone if b - a > 3]


def one(args):
    row, out = args
    x = sound(row)
    level, _ = measure.level_and_bright(x)
    key, harm = pitch(x, level, row["instrument"])
    notes = tidy_notes(written(row["notes"]), key, harm, float(row["from"] or 0))
    if len(notes) < 3:
        return row, 0, 0
    held = np.concatenate([key[a + 5 : b - 3] - k for a, b, k in notes if b - a > 20])
    held = held[np.abs(held) < 0.7]
    tuning = float(np.median(held))
    # A wrong octave is none.
    now = np.full(len(key), np.nan)
    for a, b, k in notes:
        now[max(a - 10, 0) : b + 16] = k
    key[np.abs(key - now) > 6] = np.nan
    level, bright = measure.level_and_bright(x, key)
    np.savez_compressed(out / "curves" / f"{row['id']}.npz", key=key.astype(np.float32), level=level.astype(np.float32), bright=bright.astype(np.float32),
                        voiced=(~np.isnan(key)).astype(np.float32), harm=harm.astype(np.float32))
    np.save(out / "sound" / f"{row['id']}.npy", x.astype(np.float32))
    score = {"id": row["id"], "singer": row["player"], "manner": row["manner"], "vowel": row["instrument"], "end": notes[-1][1] / 100, "tuning": round(tuning, 3),
             "notes": [[a / 100, b / 100, k] for a, b, k in notes], "says": [], "loud": []}
    (out / "scores" / f"{row['id']}.json").write_text(json.dumps(score) + "\n")
    return row, len(notes), sum(b - a for a, b, _ in notes) / 100


if __name__ == "__main__":
    ask = argparse.ArgumentParser()
    ask.add_argument("list", type=Path)
    ask.add_argument("out", type=Path)
    ask.add_argument("--jobs", type=int, default=6)
    ask = ask.parse_args()
    for name in ("curves", "scores", "sound"):
        (ask.out / name).mkdir(parents=True, exist_ok=True)
    rows = list(csv.DictReader(open(ask.list)))
    with multiprocessing.Pool(ask.jobs) as pool, open(ask.out / "split.csv", "w", newline="") as f:
        table = csv.writer(f, lineterminator="\n")
        table.writerow(["id", "singer", "section", "group", "manner", "part"])
        for row, count, seconds in pool.imap(one, [(r, ask.out) for r in rows]):
            print(f"{row['id']:14}{row['part']:6}{count:5} of {len(written(row['notes'])):4} notes {seconds:6.1f} s")
            if count:
                table.writerow([row["id"], row["player"], row["instrument"], row["piece"], row["manner"], row["part"]])
