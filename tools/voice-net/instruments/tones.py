"""Single notes and scales as the lessons `voice.py material` reads: sound and pitch, and the notes as heard.

    tones.py LIST OUT [--jobs 4]

LIST is the training folder's private table (csv): id, singer (the player), section, group, part, low, high (keys), files (a pattern; the
files are joined in the order of their names, their silences cut), rate (where a file's head tells it wrong; else empty). Files with a loudness of their own must have been recorded at one gain.
"""

import argparse
import csv
import glob
import json
import multiprocessing
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "curves"))
import measure  # noqa: E402

UNDER, LEAD, TAIL = 45.0, 10, 60  # dB under the player's loudest a sound ends; hundredths of a second left about it


def hertz(key):
    return 440 * 2 ** ((float(key) - 69) / 12)


def read(file, low, true=None):
    import soundfile
    from scipy.signal import butter, resample_poly, sosfiltfilt

    x, rate = soundfile.read(file, always_2d=True)
    x, rate = x[:, 0], int(true or rate)
    if rate != measure.RATE:
        g = np.gcd(rate, measure.RATE)
        x = resample_poly(x, measure.RATE // g, rate // g)
    return sosfiltfilt(butter(4, 0.7 * hertz(low), "high", fs=measure.RATE, output="sos"), x)


def sounding(x, loudest):
    """The file without its silences."""
    level, _ = measure.level_and_bright(x)
    on = level > loudest - UNDER
    edges = np.flatnonzero(np.diff(np.concatenate([[0], on, [0]])))
    kept = np.zeros(len(level), bool)
    for a, b in zip(edges[::2], edges[1::2]):
        if b - a > 8:
            kept[max(a - LEAD, 0) : b + TAIL] = True
    there = np.repeat(kept, measure.HOP)[: len(x)]
    return x[: len(there)][there]


def heard(key):
    """The notes in a pitch curve, [on, off, key] in seconds, and its tuning: runs about one half-tone, quick strays left out."""
    from scipy.signal import medfilt

    there = np.isfinite(key)
    line = medfilt(np.interp(np.arange(len(key)), np.flatnonzero(there), key[there]), 15)
    turn = np.angle(np.exp(2j * np.pi * line[there]).mean()) / (2 * np.pi)
    out, now, begun = [], None, 0
    for t in range(len(key) + 1):
        k = None if t == len(key) or not there[t] else line[t] - turn
        if now is not None and k is not None and abs(k - now) < 0.7:
            continue
        if now is not None and t - begun >= 8:
            out.append([begun / 100, t / 100, now])
        now, begun = (None if k is None else int(round(k))), t
    for a, b in zip(out, out[1:]):
        if 0 < b[0] - a[1] < 0.1:
            a[1] = b[0]
    return out, round(float(turn), 3)


def one(args):
    row, out = args
    files = sorted(f for pattern in row["files"].split() for f in glob.glob(pattern))
    parts = [read(f, row["low"], row.get("rate")) for f in files]
    loudest = max(np.percentile(measure.level_and_bright(x)[0], 99) for x in parts)
    fade = np.hanning(882)[:441]
    done = []
    for x in parts:
        x = sounding(x, loudest)
        if len(x) > 4410:
            x[:441] *= fade
            x[-441:] *= fade[::-1]
            done.append(x)
    x = np.concatenate(done)
    x = x[: len(x) // measure.HOP * measure.HOP]
    level, _ = measure.level_and_bright(x)
    key, harm = measure.pitch(x, level, hertz(float(row["low"]) - 1), hertz(float(row["high"]) + 1))
    _, bright = measure.level_and_bright(x, key)
    np.savez_compressed(out / "curves" / f"{row['id']}.npz", key=key.astype(np.float32), level=level.astype(np.float32), bright=bright.astype(np.float32), harm=harm.astype(np.float32))
    np.save(out / "sound" / f"{row['id']}.npy", x.astype(np.float32))
    notes, turn = heard(key)
    score = {"id": row["id"], "singer": row["singer"], "manner": "normal", "vowel": row["section"], "end": notes[-1][1], "tuning": turn, "notes": notes, "says": [], "loud": [], "least": 150}
    (out / "scores" / f"{row['id']}.json").write_text(json.dumps(score) + "\n")
    return row, len(files), len(x) / measure.RATE, np.nanquantile(key, [0.02, 0.5, 0.98]).round(1), float(np.mean(np.isfinite(key))), float(level.max() - np.percentile(level, 2))


if __name__ == "__main__":
    ask = argparse.ArgumentParser()
    ask.add_argument("list", type=Path)
    ask.add_argument("out", type=Path)
    ask.add_argument("--jobs", type=int, default=4)
    ask = ask.parse_args()
    for name in ("curves", "scores", "sound"):
        (ask.out / name).mkdir(parents=True, exist_ok=True)
    rows = list(csv.DictReader(open(ask.list)))
    with multiprocessing.Pool(ask.jobs) as pool, open(ask.out / "split.csv", "w", newline="") as f:
        table = csv.writer(f, lineterminator="\n")
        table.writerow(["id", "singer", "section", "group", "manner", "part"])
        for row, files, seconds, keys, pitched, deep in pool.imap(one, [(r, ask.out) for r in rows]):
            print(f"{row['id']:14}{row['part']:6}{files:4} files {seconds / 60:5.1f} min, keys {keys}, pitched {pitched:.0%}, {deep:.0f} dB deep", flush=True)
            table.writerow([row["id"], row["singer"], row["section"], row["group"], "normal", row["part"]])
