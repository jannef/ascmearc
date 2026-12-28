"""Whether `free` ever makes a sound far too loud, and whether what is loud by right stays as it should. Validation takes, unless PART=test (by hand, once); WHOSE=f: women's alone.

    bursts.py draws SHARED CHECKPOINT FIRST [COUNT]              COUNT sounds (1000), draws FIRST onwards: standing noises as in the lessons, no guard
    bursts.py loud SHARED CHECKPOINT OTHER RECORDINGS            the loudest tenth of the notes: how far in level and colour, beside OTHER's

A burst is a sound whose strongest 5 ms lie more than 20 dB over the usual for the loudness asked. README.md, "Bursts in the last round's `free`".
"""
import csv
import json
import os
import sys
from pathlib import Path

import numpy as np
import soundfile
import torch

import hybrid
from material import curves
from sing import SAID, load, on_frames, place

HOP, LONG = hybrid.HOP, 1200  # frames: six seconds
VOWELS = dict(zip("aeiou", SAID))


def takes(shared):
    return [r for r in csv.DictReader(open(shared / "split.csv")) if r["part"] == os.environ.get("PART", "val") and r["singer"][0] in os.environ.get("WHOSE", "fm") and r["vowel"] in VOWELS and (shared / "curves" / f"{r['id']}.npz").exists()]


def given(shared, r, singers):
    c = dict(np.load(shared / "curves" / f"{r['id']}.npz"))
    return on_frames(c, (VOWELS[r["vowel"]], []), len(c["key"]) / 100), place(r["singer"], singers)


def draws(shared, path, first, count=1000):
    voice, singers = load(path)
    voice.beyond, voice.guard, voice.rest, voice.stray = None, False, 0.0, 1.0
    rows, over = takes(shared), []
    for n in range(first, first + count):
        g, who = given(shared, rows[n % len(rows)], singers)
        g = [x[:, :LONG] for x in g]
        torch.manual_seed(100000 + n)
        with torch.no_grad():
            y = voice(*g, who)[0]
        strongest = y[: len(y) // HOP * HOP].view(-1, HOP).square().mean(1).max()
        over.append(10 * float(torch.log10(strongest + 1e-20)) - float(g[1].max()))
    over = np.array(over) - np.median(over)
    print(f"{count} sounds from {first} on: {(over > 20).sum()} bursts; the strongest {over.max():+.1f} dB over the usual, 99 of 100 under {np.quantile(over, 0.99):+.1f}")


def loud(shared, path, other, recordings):
    rows, notes, off = takes(shared), [], {}
    for r in rows:
        file = shared / "scores" / f"{r['id']}.json"
        level = np.load(shared / "curves" / f"{r['id']}.npz")["level"]
        for a, b, _ in json.loads(file.read_text())["notes"] if file.exists() else []:
            if b - a >= 0.15 and len(part := level[int(100 * a) : int(100 * b)]):
                notes.append((float(np.median(part)), r["id"], a, b))
    notes = sorted(notes, reverse=True)[: len(notes) // 10]
    which = {i for _, i, _, _ in notes}
    for name, checkpoint in (("this", path), ("other", other)):
        voice, singers = load(checkpoint)
        voice.beyond, voice.stray, off[name] = None, 0.0, []
        for n, r in enumerate(rows):
            if r["id"] not in which:
                continue
            g, who = given(shared, r, singers)
            x = torch.tensor(soundfile.read(recordings / r["file"], always_2d=True)[0].mean(1), dtype=torch.float32, device=g[0].device)
            torch.manual_seed(n)
            with torch.no_grad():
                y, z = (s[0] for s in voice(*g, who, twice=True))
            for _, i, a, b in notes:
                a, b = int(a * hybrid.RATE), int(b * hybrid.RATE)
                if i != r["id"] or b > min(len(x), len(y)) or b - a < 4096:
                    continue
                miss = curves(y[a:b])[0].median() - curves(x[a:b])[0].median()
                off[name].append([abs(float(miss)), float(hybrid.distance(y[None, a:b], x[None, a:b], z[None, a:b], sizes=(1024, 2048)))])
        del voice
    a, b = (np.array(off[k]) for k in ("this", "other"))
    level, colour = a[:, 0].mean() - b[:, 0].mean(), 100 * (np.median(a[:, 1]) / np.median(b[:, 1]) - 1)
    print(f"the loudest {len(a)} notes: level off {a[:, 0].mean():.2f} dB, the other's {b[:, 0].mean():.2f}; colour {np.median(a[:, 1]):.4f}, the other's {np.median(b[:, 1]):.4f}, {colour:+.1f} %; at most 0.2 dB and 1 % more:",
          "HOLDS" if level <= 0.2 and colour <= 1 else "FAILS")


if __name__ == "__main__":
    does, shared, *more = sys.argv[1:]
    if does == "draws":
        draws(Path(shared), more[0], *map(int, more[1:]))
    else:
        loud(Path(shared), more[0], more[1], Path(more[2]))
