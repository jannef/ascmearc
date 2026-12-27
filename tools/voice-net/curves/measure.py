"""Pitch, loudness, and brightness of a recording, 100 times a second; and of all of split.csv.

    measure.py MATERIAL SPLIT OUT [--jobs N]     one OUT/<id>.npz a take, sealed ones never opened

Frame k is centred at k/100 s. `key`: the sounding pitch in MIDI numbers, NaN where there is none.
`level` and `bright` are `ear.rs`'s (cargo xtask voice): dB of 60-12000 Hz, and of what is over 1500 Hz
against what is under (with the pitch given, over an edge that moves with it: `level_and_bright`).
"""

import argparse
import csv
import multiprocessing
import os
import sys
from pathlib import Path

for name in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS"):
    os.environ[name] = "1"

import numpy as np
from scipy.io import wavfile
from scipy.signal import resample_poly

RATE = 44100
HOP = RATE // 100
MANY = 6  # pitch candidates a frame


def read(path):
    rate, x = wavfile.read(path)
    x = x.astype(np.float64) / (1.0 if x.dtype.kind == "f" else float(np.iinfo(x.dtype).max))
    x = x.mean(axis=1) if x.ndim > 1 else x
    return x if rate == RATE else resample_poly(x, RATE, rate)


def frames(x, n):
    """The windows of n samples round each hundredth of a second; silence past the ends."""
    count = len(x) // HOP
    x = np.pad(x, (n // 2, n))
    return np.lib.stride_tricks.sliding_window_view(x, n)[::HOP][:count]


def level_and_bright(x, key=None):
    """dB of 60-12000 Hz, and of what is over the edge against what is under it. The edge is 1500 Hz; with `key` (the pitch curve in semitones, one a
    hundredth of a second, nan where there is none: there it goes from the one before to the next, or the edge would jump) it is 2.5 times the fundamental where that is higher, or a high note's own fundamental would count as treble."""
    n = 1024
    window = 0.5 - 0.5 * np.cos(2 * np.pi * np.arange(n) / n)
    power = np.abs(np.fft.rfft(frames(x, n) * window)) ** 2
    bin_ = lambda f: round(f * n / RATE)
    edge = np.full(len(power), 1500.0)
    if key is not None:
        key = np.asarray(key, float)
        if len(known := np.flatnonzero(np.isfinite(key))):
            edge = np.maximum(1500, 2.5 * 440 * 2 ** ((np.interp(np.arange(len(power)), known, key[known]) - 69) / 12))
    split = np.minimum(np.round(edge * n / RATE).astype(int), bin_(12000) - 1)[:, None]
    at = np.arange(power.shape[1])[None]
    under = np.where((at >= bin_(60)) & (at < split), power, 0).sum(1)
    over = np.where((at >= split) & (at < bin_(12000)), power, 0).sum(1)
    db = lambda p: 10 * np.log10(np.maximum(p, 1e-20))
    return db(under + over), db(over) - db(under)


def pitch(x, level, low, high):
    """The take's pitch: the autocorrelation of a window over the window's own (Boersma 1993), the
    best way through each frame's best few peaks."""
    n = int(3 * RATE / low)
    window = np.hanning(n)
    size = 2 ** int(np.ceil(np.log2(2 * n)))
    own = np.fft.irfft(np.abs(np.fft.rfft(window, size)) ** 2)
    own /= own[0]
    first, last = int(RATE / high), int(RATE / low) + 2
    keys, likes = [], []
    all_frames = frames(x, n)
    for at in range(0, len(all_frames), 2000):
        part = all_frames[at : at + 2000]
        part = (part - part.mean(1, keepdims=True)) * window
        r = np.fft.irfft(np.abs(np.fft.rfft(part, size)) ** 2)[:, : last + 1]
        r = r / np.maximum(r[:, :1], 1e-12) / own[: last + 1]
        inner = r[:, first:last]
        before, after = r[:, first - 1 : last - 1], r[:, first + 1 : last + 1]
        peak = (inner > before) & (inner >= after)
        # A higher pitch is preferred a little: twice the cycle is as good a likeness.
        rank = np.where(peak, inner - 0.02 * np.log2(np.arange(first, last) / first), -1.0)
        best = np.argsort(-rank, axis=1)[:, :MANY]
        take = lambda a: np.take_along_axis(a, best, 1)
        a, b, c = take(before), take(inner), take(after)
        bend = np.where(np.abs(a - 2 * b + c) > 1e-12, a - 2 * b + c, -1.0)
        shift = np.clip(0.5 * (a - c) / bend, -0.5, 0.5)
        keys.append(69 + 12 * np.log2(RATE / (best + first + shift) / 440))
        likes.append(np.where(take(rank) > 0, take(rank), -1.0))
    key, like = np.concatenate(keys), np.concatenate(likes)
    found = best_way(key, like, level)
    # Once more near the voice's own range: a breath's hiss has a pitch of its own, far from it.
    if (~np.isnan(found)).sum() > 20:
        like = like - 0.4 * (np.abs(key - np.nanmedian(found)) > 15)
        found = best_way(key, like, level)
    voiced = ~np.isnan(found)
    for a, b in zip(*(np.flatnonzero(np.diff(np.concatenate([[0], voiced, [0]])) == d) for d in (1, -1))):
        if b - a < 5:
            found[a:b] = np.nan
    near = np.abs(key - np.nan_to_num(found)[:, None]).argmin(1)
    return found, np.where(np.isnan(found), 0, like[np.arange(len(key)), near])


def best_way(key, like, level):
    """One of each frame's candidates or none, so that the whole costs least."""
    count = len(key)
    # The last candidate is none at all.
    quiet = level < np.percentile(level, 95) - 38
    none = np.where(quiet, 0.05, 0.55)
    cost = np.concatenate([np.where(like > 0, 1 - like, 9.0) + quiet[:, None] * 1.0, none[:, None]], 1)
    key = np.concatenate([key, np.zeros((count, 1))], 1)
    sum_, back = cost[0], np.zeros((count, MANY + 1), int)
    for t in range(1, count):
        step = np.minimum(np.abs(key[t][:, None] - key[t - 1][None]) * 0.12, 1.2)
        step[-1, :] = step[:, -1] = 0.35
        step[-1, -1] = 0.0
        way = step + sum_[None]
        back[t] = way.argmin(1)
        sum_ = way.min(1) + cost[t]
    path = np.zeros(count, int)
    path[-1] = sum_.argmin()
    for t in range(count - 1, 0, -1):
        path[t - 1] = back[t, path[t]]
    voiced = path < MANY
    rows = np.arange(count)
    return np.where(voiced, key[rows, path], np.nan)


def measure(x, singer):
    low, high = (130, 1300) if singer[0] == "f" else (65, 1000)
    level, bright = level_and_bright(x)
    key, harm = pitch(x, level, low, high)
    return {
        "key": key.astype(np.float32),
        "level": level.astype(np.float32),
        "bright": bright.astype(np.float32),
        "voiced": (~np.isnan(key)).astype(np.float32),
        "harm": harm.astype(np.float32),
    }


def job(args):
    path, singer, out = args
    try:
        np.savez_compressed(out, **measure(read(path), singer))
        return None
    except Exception as e:  # one bad file is a row of the report
        return f"{path}: {e}"


if __name__ == "__main__":
    ask = argparse.ArgumentParser()
    ask.add_argument("material", type=Path)
    ask.add_argument("split", type=Path)
    ask.add_argument("out", type=Path)
    ask.add_argument("--jobs", type=int, default=4)
    ask = ask.parse_args()
    todo = []
    for row in csv.DictReader(open(ask.split)):
        if row["part"] in ("train", "val", "test"):
            todo.append((ask.material / row["file"], row["singer"], ask.out / f"{row['id']}.npz"))
    assert len({t[2] for t in todo}) == len(todo), "two files of one name"
    with multiprocessing.Pool(ask.jobs) as pool:
        bad = [b for b in pool.imap_unordered(job, todo) if b]
    print(len(todo), "takes,", len(bad), "failed", *bad, sep="\n", file=sys.stderr)
