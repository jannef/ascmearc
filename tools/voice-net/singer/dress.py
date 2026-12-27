"""What a trained rung lacks, laid over it by hand: breath, life, a brighter top. For the ear, to learn what is
worth teaching.

    python dress.py CHECKPOINT SHARED OUT.wav --sung NAME [--who f1,f3] [--breath DB] [--life SHARE] [--top DB] [--bands DB,...]

- Breath: all of its noise louder.
- Life: slow chance in ten bands' strength, drawn as real takes differ from what the network sings on their own
  curves: this much at 1 to 20 Hz, each band nearly by itself.
- Top: a shelf from 4.5 kHz up.
"""
import argparse
import json
import math
import pathlib

import numpy as np
import soundfile
import torch

import hybrid
from measure import HOP, RATE
from sing import load, on_frames, place, usual

CENTRES = [374, 917, 1470, 2121, 2915, 3912, 5196, 6928, 9165, 12124]
# dB rms of a real take less ours, for rates of 1-4, 4-8 and 8-20 Hz (48 takes of seven sopranos).
RATES = [(1, 4), (4, 8), (8, 20)]
MOVES = [
    [1.11, 1.43, 2.00, 1.52, 1.64, 1.46, 2.04, 1.94, 1.89, 1.79],
    [1.16, 2.18, 2.54, 1.94, 2.05, 2.03, 2.11, 1.94, 1.95, 1.96],
    [0.57, 1.11, 1.25, 1.30, 1.45, 1.53, 1.76, 1.27, 1.24, 1.22],
]
# How alike two bands move, by how many bands apart they are (the middle over the pairs).
ALIKE = [1, 0.14, 0, 0, 0, 0, 0, 0, 0, 0]


def life(frames, chance):
    """[frames, 10] dB."""
    r = np.random.default_rng(chance)
    alike = np.array([[ALIKE[abs(a - b)] for b in range(10)] for a in range(10)])
    values, vectors = np.linalg.eigh(alike)
    root = vectors * np.sqrt(values.clip(0))
    f = np.fft.rfftfreq(frames, HOP / RATE)
    total = np.zeros((frames, 10))
    for (low, high), much in zip(RATES, MOVES):
        white = np.fft.rfft(r.standard_normal((frames, 10)), axis=0) * ((f >= low) & (f < high))[:, None]
        x = np.fft.irfft(white, frames, axis=0) @ root.T
        total += x / x.std(0) * np.array(much)
    return total


def between(freq):
    """[bins, 10]: each band's share in each bin, straight lines over the logarithm."""
    at = np.log(np.maximum(freq, 1))
    return np.stack([np.interp(at, np.log(CENTRES), row) for row in np.eye(10)], 1)


def dressed(voice, given, who, breath=0.0, share=0.0, top=0.0, chance=1, bands=None):
    f0, level, bright, voiced, vowel = given
    frames, size = f0.shape[1], hybrid.SIZES[voice.kind]
    freq = np.linspace(0, RATE / 2, size // 2 + 1)
    db = top * np.clip(np.log(np.maximum(freq, 1) / 3800) / math.log(5200 / 3800), 0, 1)[None]
    if bands:
        db = db + (between(freq) @ np.array(bands))[None]
    if share:
        db = db + share * life(frames, chance) @ between(freq).T
    gain = torch.tensor(10 ** (db / 20), dtype=torch.float32, device="cuda")
    torch.manual_seed(chance)
    tone, air, puffs = voice.net.filters(voice.controls(f0, level, bright, voiced, vowel), f0, level, who)
    phase, comb = hybrid.excite(f0, torch.zeros(1, device="cuda"))
    noise = torch.randn(1, frames * HOP, device="cuda") * math.sqrt(0.5 * RATE / 48000) * puffs(phase)
    air = hybrid.spectrum(noise, size) * air * 10 ** (breath / 20)
    return hybrid.sound((hybrid.spectrum(comb, size) * tone + air) * gain, frames * HOP)[0]


def main():
    parser = argparse.ArgumentParser()
    for name in ("checkpoint", "shared", "out"):
        parser.add_argument(name)
    parser.add_argument("--sung", required=True)
    parser.add_argument("--who")
    for name in ("--breath", "--life", "--top", "--lift"):
        parser.add_argument(name, type=float, default=0.0)
    parser.add_argument("--heat", type=float, default=1.0, help="how much of the chance a network with life is given")
    parser.add_argument("--stray", type=float, default=0.0, help="how far from the usual voice one draw may stand (noises that hold still)")
    parser.add_argument("--beyond", action="store_true", help="sing also what lies outside the lessons")
    parser.add_argument("--bands", help="dB for each of the ten bands, with commas")
    parser.add_argument("--chance", type=int, default=1)
    a = parser.parse_args()
    torch.cuda.set_per_process_memory_fraction(0.12)
    import csv

    shared = pathlib.Path(a.shared)
    voice, singers = load(a.checkpoint)
    voice.heat, voice.stray = a.heat, a.stray
    curves = dict(np.load(shared / "sung" / f"{a.sung}.npz"))
    score = json.loads((shared / "sung" / f"{a.sung.split('-')[0]}.json").read_text())
    given = on_frames(curves, (score["vowel"], score["says"]), len(curves["key"]) / 100)
    who = a.who or score["singer"]
    level, bright = usual(shared, {r["id"]: r for r in csv.DictReader(open(shared / "split.csv"))}, who, score["vowel"])
    given[1], given[2] = given[1] + float(level) + a.lift, given[2] + float(bright)
    if not a.beyond:
        hybrid.known(*given[:4])
    with torch.no_grad():
        y = dressed(voice, given, place(who, singers), a.breath, a.life, a.top, a.chance, a.bands and [float(x) for x in a.bands.split(",")])
    soundfile.write(a.out, y.cpu().numpy(), RATE, subtype="FLOAT")


if __name__ == "__main__":
    main()
