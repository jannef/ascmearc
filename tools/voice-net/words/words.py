"""Sings a score with words: the performer's curves, the hybrid's voice, the table's consonants.

    words.py SCORE.txt OUT.wav --voice PLAIN.pt --performer RUN --shared SHARED [--ipa ipa.toml]
             [--who f1,f2:0.5] [--manner vibrato] [--seed 1] [--up 0]

SCORE: `signs.py`. OUT: 48 kHz, one channel, -22 LUFS, no hall; and OUT.json, when each sound begins and ends.
"""

import argparse
import csv
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "singer"), str(HERE.parent / "curves")]

import numpy as np
import soundfile
import torch
from scipy.signal import resample_poly

import hybrid
import mouth
import signs
from judge import frames, open_net, perform
from measure import HOP, RATE
from phrases import LEAD, SINGERS, STEP, TAIL, Phrase, knows
from sing import load, place, usual

SOPRANOS = "f1,f2,f3,f4,f6,f7,f9"
# dB of an "ah" of the two voices the table's hisses were set beside (Woglinde A, Wellgunde), E4 to D5, at no gain.
BESIDE = -7.3
STEEP = 300.0  # dB a second


def shares(laid, t):
    """The vowels' shares at the seconds `t`."""
    out = np.zeros((len(t), 5))
    for _, at, over, to in laid.vowels:
        x = np.clip((t - at) / max(over, 1e-3), 0, 1)[:, None]
        out += (np.array(to) - out) * x * x * (3 - 2 * x)
    return out


def notes_of(laid):
    """The notes as the voice meets them: the pitch leaves where a note's consonants begin, and a breath begins
    with the first of its consonants that has a voice."""
    notes = np.array(laid.notes, float)
    notes[1:, 0] = laid.leaves[1:]
    notes[:-1, 1] = notes[1:, 0]
    first = notes[0, 0]
    for h in reversed([h for h in laid.held if h.at < laid.notes[0][0]]):
        if h.row["mouth"][0][2] >= 40 or "breath" in h.row:
            break
        first = h.at
    notes[0, 0] = first
    return notes


def performed(laid, net, who, manner, seed):
    """The performer's breath: when it begins, and [frames of 1/100 s, (key, level, bright)]."""
    notes = notes_of(laid) * [100, 100, 1]
    first = int(notes[0, 0]) - LEAD
    notes = notes - [first, first, 0]
    length = (int(notes[-1, 1]) + TAIL) // STEP * STEP
    knows_, now = knows(notes, length, "ah", manner)
    phrase = Phrase("", "", "", 0, notes, knows_, now, None)
    mean = net.who(torch.tensor([SINGERS.index(s.split(":")[0]) for s in who.split(",")])).mean(0, keepdim=True).detach()
    return first / 100, frames(perform(net, [phrase], seed, 1.0, "cpu", mean)[0])


def curves(breaths, end, net, who, manner, seed):
    """All breaths on the hybrid's frames: seconds, key, level (dB, -60 where nothing sings), bright, shares."""
    t = np.arange(int(end * RATE) // HOP) * HOP / RATE
    key, level, bright, said = np.full(len(t), np.nan), np.full(len(t), -60.0), np.zeros(len(t)), np.zeros((len(t), 5))
    for k, laid in enumerate(breaths):
        begin, x = performed(laid, net, who, manner, seed + k)
        at = begin + np.arange(len(x)) / 100
        inside = (t >= at[0]) & (t <= at[-1])
        y = np.stack([np.interp(t[inside], at, c) for c in x.T], 1)
        # A breath that begins or ends without voice has none before it or after.
        silent = lambda h: h.row["mouth"][0][2] >= 40
        if laid.held and silent(laid.held[0]) and laid.held[0].at < laid.notes[0][0]:
            y[t[inside] < laid.held[0].to, 1] = -60
        if laid.held and silent(laid.held[-1]) and laid.held[-1].at > laid.vowels[-1][1]:
            y[t[inside] > laid.held[-1].at + 0.01, 1] = -60
        louder = y[:, 1] > level[inside]
        use = np.flatnonzero(inside)[louder]
        key[use], level[use], bright[use] = y[louder].T
        until = breaths[k + 1].notes[0][0] - 0.3 if k + 1 < len(breaths) else end
        span = (t >= (0 if k == 0 else begin - 0.3)) & (t < max(until, at[-1]))
        said[span] = shares(laid, t)[span]
    known = np.isfinite(key)
    key = np.interp(t, t[known], key[known])
    # The performer knows nothing under -30: from there the voice comes and goes as steeply as it can.
    sung = np.flatnonzero(level > -29)
    away = np.abs(t - t[sung[np.clip(np.searchsorted(sung, np.arange(len(t))), 0, len(sung) - 1)]])
    away = np.minimum(away, np.abs(t - t[sung[np.clip(np.searchsorted(sung, np.arange(len(t)), "right") - 1, 0, len(sung) - 1)]]))
    level = np.where(level > -29, level, np.maximum(-29 - STEEP * away, -60))
    return t, key, level, bright, said


def loudness(path):
    done = subprocess.run(["ffmpeg", "-nostdin", "-i", path, "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True)
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", done.stderr)[-1])


def write(path, x, rate=RATE):
    x = resample_poly(x, 160, 147) if rate == 44100 else x
    with tempfile.TemporaryDirectory() as folder:
        test = Path(folder) / "x.wav"
        soundfile.write(test, 0.1 * x / np.abs(x).max(), 48000, subtype="FLOAT")
        x = 0.1 * x / np.abs(x).max() * 10 ** ((-22 - loudness(test)) / 20)
    assert np.abs(x).max() < 0.98, "it would clip"
    soundfile.write(path, x, 48000, subtype="PCM_16")


class Singer:
    """Who sings: the hybrid's numbers for curves and vowels, and this throat's length."""

    def __init__(self, checkpoint, shared, who):
        self.voice, singers = load(checkpoint)
        self.who = place(who, singers)
        rows = {r["id"]: r for r in csv.DictReader(open(Path(shared) / "split.csv"))}
        self.usual = np.array([usual(Path(shared), rows, who, v) for v in signs.VOWELS])
        t = np.zeros(200)
        found = {}
        for k, v in enumerate(signs.VOWELS):
            p = self.numbers(t + 67, t, t, np.eye(5)[[k] * 200])
            found[v] = p["freq"][100].tolist()
        self.short = mouth.throat(found)

    def numbers(self, key, level, bright, said):
        """Level and brightness are off each vowel's own usual."""
        tensor = lambda y: torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")[None]
        level = np.maximum(level + said @ self.usual[:, 0], -60)
        bright = bright + said @ self.usual[:, 1]
        f0 = tensor(440 * 2 ** ((key - 69) / 12))
        with torch.no_grad():
            p = self.voice.net.numbers(hybrid.controls(f0, tensor(level), tensor(bright), torch.ones_like(f0), tensor(said)), f0, tensor(level), self.who)
        return {k: v[0] for k, v in p.items()}


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("score")
    ask.add_argument("out", type=Path)
    for name in ("voice", "performer", "shared"):
        ask.add_argument(f"--{name}", required=True)
    ask.add_argument("--ipa", default=HERE.parents[2] / "assets/data/sounds/ipa.toml")
    ask.add_argument("--who", default=SOPRANOS)
    ask.add_argument("--manner", default="vibrato")
    ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--up", type=int, default=0, help="semitones the whole is sung higher")
    ask.add_argument("--memory", type=float, default=1.0, help="GB of the card at most")
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(ask.memory / 16)
    breaths = signs.lay(signs.read(Path(ask.score).read_text()), signs.Table(ask.ipa))
    for laid in breaths:
        laid.notes = [[a, b, k + ask.up] for a, b, k in laid.notes]
    end = breaths[-1].notes[-1][1] + 0.6
    singer = Singer(ask.voice, ask.shared, ask.who)
    net = open_net(ask.performer, len(knows(np.array([[0, 50, 60.0]]), 50, "ah", "vibrato")[0][0]), "cpu")
    t, key, level, bright, said = curves(breaths, end, net, ask.who, ask.manner, ask.seed)
    held = [h for laid in breaths for h in laid.held]
    with torch.no_grad():
        x = mouth.render(singer.numbers(key, level, bright, said), held, RATE, HOP, short=singer.short, usual=BESIDE, seed=ask.seed)
    write(ask.out, x.cpu().numpy())
    sounds = [{"notes": b.notes, "vowels": [v[:3] for v in b.vowels], "consonants": [(h.ipa, h.at, h.to) for h in b.held]} for b in breaths]
    ask.out.with_suffix(".json").write_text(json.dumps(sounds, ensure_ascii=False, indent=1))
    print(ask.out.name, f"{end:.1f} s, throat {singer.short:.3f}")


if __name__ == "__main__":
    main()
