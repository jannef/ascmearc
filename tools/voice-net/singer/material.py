"""All takes that may be used, measured once and kept as one file to train from.

    python material.py SHARED VOICE_TRAINING OUT.pt [SHARD OF]

With a shard only every OF-th take, into OUT.pt.SHARD (else .0); `train.py` reads them all.

The split is `split.csv` of the shared features; sealed and unused takes are never opened. For each
take: the sound (44.1 kHz, 16 bits), and every 220 samples its pitch (Hz, true to the cycle), its
level and its brightness, as the performance curves define them (`tools/voice-net/FORMAT.md`), and
how unlike itself it is from cycle to cycle (over 0.2: no pitch).
"""
import csv
import pathlib
import sys

import numpy as np
import soundfile
import torch

import measure
from measure import HOP, RATE

VOWELS = {"a": 0, "e": 1, "i": 2, "o": 3, "u": 4}


def curves(x, f0=None):
    """What `../curves/measure.py` calls level and brightness, to the bit's rounding (`check_sing.py`): level (dB, 60 Hz to 12 kHz) and brightness (dB, what is over 1500 Hz over what is under; with `f0`, one a frame, over 2.5 times that where it is higher)."""
    window = torch.hann_window(1024, device=x.device)
    power = torch.fft.rfft(measure.frames(x, 1024) * window).abs() ** 2
    hertz = torch.arange(513, device=x.device) * RATE / 1024
    edge = torch.full((len(power), 1), 1500.0, device=x.device)
    if f0 is not None:
        some = f0[: len(power)].to(x.device)
        edge[: len(some), 0] = (2.5 * some).clamp(1500, 11000)
    heard = power * ((hertz >= 60) & (hertz < 12000))
    under, over = (heard * (hertz < edge)).sum(-1) + 1e-9, (heard * (hertz >= edge)).sum(-1) + 1e-9
    return 10 * torch.log10(under + over), 10 * torch.log10(over / under)


def doubt(f0, path):
    """The share of the moments with a pitch where the curves' (another method's) is over a semitone off."""
    key = np.load(path)["key"]
    at = np.round(np.arange(len(key)) / 100 * RATE / HOP).astype(int)
    at, key = at[at < len(f0)], key[at < len(f0)]
    off = np.abs(69 + 12 * np.log2(f0[at] / 440) - key)
    return (off[np.isfinite(off)] > 1).mean()


def main(shared, root, out, shard=0, of=1):
    torch.cuda.set_per_process_memory_fraction(0.12)  # the card is shared
    rows = [r for r in csv.DictReader(open(pathlib.Path(shared) / "split.csv")) if r["part"] in ("train", "val", "test")]
    rows = rows[int(shard) :: int(of)]
    takes = []
    for k, row in enumerate(rows):
        x, rate = soundfile.read(pathlib.Path(root) / row["file"], dtype="float32", always_2d=True)
        if row["vowel"] not in VOWELS and row["vowel"] != "song" or rate != RATE or len(x) < RATE:
            print("left out", row["id"], row["vowel"], rate, len(x), flush=True)
            continue
        x = torch.tensor(x.mean(1), device="cuda")[: 40 * RATE]
        f0, unlike = measure.yin(x)
        f0 = measure.refine(x, f0, rounds=3)
        level, bright = curves(x)
        if (off := doubt(f0.cpu().numpy(), pathlib.Path(shared) / "curves" / f"{row['id']}.npz")) > 0.2:
            print("left out", row["id"], f"{off:.0%} of its pitches doubtful", flush=True)
            continue
        takes.append({key: row[key] for key in ("id", "singer", "vowel", "manner", "group", "part")} | {
            "sound": (x * 32767).round().clamp(-32768, 32767).to(torch.int16).cpu(),
            "scale": "shared", "f0": f0.cpu(), "unlike": unlike.cpu(), "level": level[: len(f0)].cpu(), "bright": bright[: len(f0)].cpu(),
        })
        if k % 100 == 0:
            print(k, len(rows), row["id"], f"{float(f0.median()):.0f} Hz", flush=True)
    torch.save(takes, f"{out}.{shard}")
    seconds = {p: sum(len(t["sound"]) for t in takes if t["part"] == p) / RATE / 3600 for p in ("train", "val", "test")}
    print("hours", {p: round(s, 2) for p, s in seconds.items()}, len(takes), "takes")


if __name__ == "__main__":
    main(*sys.argv[1:])
