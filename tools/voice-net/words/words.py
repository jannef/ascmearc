"""Sings a score with words: the performer's curves, the hybrid's voice, the table's consonants.

    words.py SCORE.txt OUT.wav --voice PLAIN.pt --performer RUN --shared SHARED [--ipa ipa.toml]
             [--trial TOML] [--who f1,f2:0.5] [--manner vibrato] [--seed 1] [--up 0]
             [--with B.txt,C.txt --among trio]

SCORE: `signs.py`. OUT: 48 kHz, one channel, -22 LUFS, no hall; and OUT.json, when each sound begins and ends.
--with: the scores of those who sing beside this one, on the same clock; `../curves/together.py` says what changes.
"""

import argparse
import csv
import json
import re
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "singer"), str(HERE.parent / "curves")]

import numpy as np
import soundfile
import torch
from scipy.signal import resample_poly

import asked
import hybrid
import mouth
import signs
import together
from breath import breath
from judge import frames, open_net
from limit import limited
from measure import HOP, RATE
from phrases import LEAD, SINGERS, STEP, TAIL, Phrase, knows
from sing import load, place, usual

SOPRANOS = "f1,f2,f3,f4,f6,f7,f9"
# dB of an "ah" of the two voices the table's hisses were set beside (Woglinde A, Wellgunde), E4 to D5, at no gain.
BESIDE = -7.3
STEEP = 300.0  # dB a second


def shares(laid, t, more=()):
    """The vowels' shares at the seconds `t`; `more`: the signs that the voice knows beside the five."""
    out = np.zeros((len(t), 5 + len(more)))
    for sign, at, over, to in laid.vowels:
        sign = sign or signs.REST
        sign = sign if sign in more else sign.rstrip("\u032f")
        to = np.eye(len(more))[more.index(sign)] if sign in more else to
        to = np.concatenate([np.zeros(5), to]) if sign in more else np.concatenate([to, np.zeros(len(more))])
        x = np.clip((t - at) / max(over, 1e-3), 0, 1)[:, None]
        out += (to - out) * x * x * (3 - 2 * x)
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
    # The voice goes on to the breath's last sound that has one: a consonant without shuts it off itself.
    last = [h for h in laid.held if h.final]
    voiced = [h for h in last if not mouth.obstruent(h)]
    notes[-1, 1] = voiced[-1].to - 0.02 if voiced else last[0].at + 0.03 if last else laid.end
    return notes


def scored(path, others, among, who, seed):
    """The breaths of a score, and for each the share of the vibrato left on its notes: None for one who sings alone."""
    text = Path(path).read_text()
    breaths = signs.read(text)
    if not others:
        return breaths, [None] * len(breaths)
    beside = [note for other in others.split(",") for breath in signs.read(Path(other).read_text()) for note in breath]
    share = together.RULES["vibrato"][among]
    left = [[share if together.with_others(note, beside) else 1 for note in breath] for breath in breaths]
    # Of two on one score each has moments of their own.
    return together.moved(breaths, beside, np.random.default_rng([zlib.crc32((who + text).encode()), seed])), left


def performed(laid, net, who, manner, seed, left=None, rests=(None, None)):
    """The performer's breath: when it begins, and [frames of 1/100 s, (key, level, bright)]."""
    notes = notes_of(laid) * [100, 100, 1]
    first = int(notes[0, 0]) - LEAD
    notes = notes - [first, first, 0]
    length = (int(notes[-1, 1]) + TAIL) // STEP * STEP
    mean = net.who(torch.tensor([SINGERS.index(s.split(":")[0]) for s in who.split(",")])).mean(0, keepdim=True).detach()
    if asked.takes_words(net):
        phrase, over = asked.asked(notes, length, manner, [laid.loud] * len(notes), None, rests)
        x = asked.sung(net, phrase, over, mean, seed)
    else:
        x = breath(net, Phrase("", "", "", 0, notes, *knows(notes, length, "ah", manner), None), mean, seed, laid.loud)
    return first / 100, frames(x if left is None else together.narrowed(x, notes / STEP, left))


def between(breaths, k):
    """The rests before and after the breath `k`, from note to note as written, in seconds."""
    ends = [(b.notes[0][0], b.notes[-1][1]) for b in breaths]
    return ends[k][0] - ends[k - 1][1] if k else None, ends[k + 1][0] - ends[k][1] if k + 1 < len(ends) else None


def curves(laid, net, who, manner, seed, left=None, rests=(None, None)):
    """A breath on the hybrid's frames: when it begins (s), key, level (dB), brightness, and the vowels' shares."""
    first, x = performed(laid, net, who, manner, seed, left, rests)
    begin = min([first] + [h.at for h in laid.held]) - 0.1
    t = begin + np.arange(int((laid.end + 0.6 - begin) * RATE) // HOP) * HOP / RATE
    at = first + np.arange(len(x)) / 100
    key, level, bright = (np.interp(t, at, c) for c in x.T)
    # The performer knows nothing under -30: from there the voice comes and goes as steeply as it can.
    sung = at[x[:, 1] > -29]
    level = np.where((t >= sung[0]) & (t <= sung[-1]), level, np.maximum(-29 - STEEP * np.maximum(sung[0] - t, t - sung[-1]), -100))
    for h in laid.held:
        long, sag = h.to - h.at, signs.SAGS.get(h.ipa, 0.0) * min(h.pace, 1.0)
        key = key - sag * np.sin(np.pi * np.clip((t - h.at) / long, 0, 1)) ** 2
    return begin, key, level, bright, shares(laid, t)


def heard(x, breaths):
    """Refuses a sound in which a sung vowel is missing."""
    loud = lambda a, b: 10 * np.log10(np.mean(x[int(a * RATE) : int(b * RATE)] ** 2) + 1e-12)
    each = [(a, loud(a + 0.3 * (b - a), a + 0.6 * (b - a))) for laid in breaths for a, b, _ in laid.notes]
    middle = np.median([level for _, level in each])
    missing = [f"{a:.2f} s" for a, level in each if level < middle - 25]
    assert not missing, f"nothing is sung at {missing}"


def loudness(path):
    done = subprocess.run(["ffmpeg", "-nostdin", "-i", path, "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True)
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", done.stderr)[-1])


def write(path, x, rate=RATE, notes=()):
    x = limited(resample_poly(x, 160, 147) if rate == 44100 else x, 48000, notes)
    with tempfile.TemporaryDirectory() as folder:
        test = Path(folder) / "x.wav"
        soundfile.write(test, 0.1 * x / np.abs(x).max(), 48000, subtype="FLOAT")
        x = 0.1 * x / np.abs(x).max() * 10 ** ((-22 - loudness(test)) / 20)
    assert np.abs(x).max() < 0.98, "it would clip"
    soundfile.write(path, x, 48000, subtype="PCM_16")


class Singer:
    """Who sings: the hybrid's numbers for curves and vowels, and this throat's length."""

    def __init__(self, checkpoint, shared, who, louder=0.0, beyond=False):
        self.voice, singers = load(checkpoint)
        self.louder, self.beyond = louder, beyond
        self.who = place(who, singers)
        rows = {r["id"]: r for r in csv.DictReader(open(Path(shared) / "split.csv"))}
        self.usual = np.array([usual(Path(shared), rows, who, v) for v in signs.VOWELS]) + [louder, 0]
        t = np.zeros(200)
        found = {}
        for k, v in enumerate(signs.VOWELS):
            p = self.numbers(t + 67, t, t, np.eye(5)[[k] * 200])
            found[v] = p["freq"][100].tolist()
        self.short = mouth.throat(found)

    def numbers(self, key, level, bright, said):
        """Level and brightness are off each vowel's own usual."""
        tensor = lambda y: torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")[None]
        level = np.maximum(level + said @ self.usual[:, 0], -34)
        bright = bright + said @ self.usual[:, 1]
        f0 = tensor(440 * 2 ** ((key - 69) / 12))
        if not self.louder and not self.beyond:
            hybrid.known(f0, tensor(level), tensor(bright), torch.ones_like(f0))
        with torch.no_grad():
            p = self.voice.net.numbers(self.voice.controls(f0, tensor(level), tensor(bright), torch.ones_like(f0), tensor(said)), f0, tensor(level), self.who)
        return {k: v[0] for k, v in p.items()}


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("score")
    ask.add_argument("out", type=Path)
    for name in ("voice", "performer", "shared"):
        ask.add_argument(f"--{name}", required=True)
    ask.add_argument("--ipa", default=HERE.parents[2] / "assets/data/sounds/ipa.toml")
    ask.add_argument("--trial", type=Path, help="a second table over the first, of numbers to try")
    ask.add_argument("--who", default=SOPRANOS)
    ask.add_argument("--manner", default="vibrato")
    ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--hiss", type=float, default=0.0, help="dB more for s, z, and ʃ")
    ask.add_argument("--louder", type=float, default=0.0, help="dB the hybrid is asked for above what it learned (25.84: as the samples before 2026-12-26, 01:40)")
    ask.add_argument("--up", type=int, default=0, help="semitones the whole is sung higher")
    ask.add_argument("--beyond", action="store_true", help="sing also what lies outside the lessons")
    ask.add_argument("--with", dest="others", help="the scores of the others who sing, with commas")
    ask.add_argument("--among", default="trio", choices=together.RULES["vibrato"])
    ask.add_argument("--memory", type=float, default=1.0, help="GB of the card at most")
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(ask.memory / 16)
    table = signs.Table(ask.ipa, ask.trial)
    for sign in "szʃ":
        table.signs[sign]["consonant"]["noise"][2] += ask.hiss
    breaths, left = scored(ask.score, ask.others, ask.among, ask.who, ask.seed)
    breaths = signs.lay(breaths, table)
    for laid in breaths:
        laid.notes = [[a, b, k + ask.up] for a, b, k in laid.notes]
    singer = Singer(ask.voice, ask.shared, ask.who, ask.louder, ask.beyond)
    net = open_net(ask.performer, None, "cpu")
    x = np.zeros(int((breaths[-1].end + 0.8) * RATE))
    for k, laid in enumerate(breaths):
        begin, *given = curves(laid, net, ask.who, ask.manner, ask.seed + k, left[k], between(breaths, k))
        torch.manual_seed(ask.seed + k)
        with torch.no_grad():
            y = mouth.render(singer.numbers(*given), laid, begin, RATE, HOP, short=singer.short, usual=BESIDE, seed=ask.seed + k).cpu().numpy()
        at = int(begin * RATE)
        y, at = y[max(-at, 0) :], max(at, 0)
        x[at : at + len(y)] += y[: len(x) - at]
    heard(x, breaths)
    write(ask.out, x, notes=[n for b in breaths for n in b.notes])
    sounds = [{"notes": b.notes, "vowels": [v[:3] for v in b.vowels], "consonants": [(h.ipa, h.at, h.to) for h in b.held]} for b in breaths]
    ask.out.with_suffix(".json").write_text(json.dumps(sounds, ensure_ascii=False, indent=1))
    print(ask.out.name, f"{len(x) / RATE:.1f} s, throat {singer.short:.3f}")


if __name__ == "__main__":
    main()
