"""A score with words, its vowels sung by a rung that has no numbers for the consonants to bend (`free`).

    python sung_words.py SCORE.txt OUT.wav --voice FREE.pt --mouth PLAIN.pt --performer RUN --shared SHARED [--trial TOML]
                         [--who f1,f2:0.5] [--seed 1] [--up 0] [--plain] [--with B.txt,C.txt --among trio]

`../words` bends today's mouth. Both networks sing the same curves; what the consonants change in the plain mouth from frame
to frame (its bent response over its unbent one, and the voice's share) is laid as a filter on the free voice, and the hisses, the h's
breath and the last breath are added as `mouth.render` makes them. `--plain`: the plain voice itself through the same filter, to hear
what the way costs against `words.py`.
"""
import argparse
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "words"), str(HERE.parent / "curves")]

import numpy as np
import torch

import mouth
import signs
import singer
import words
from judge import open_net
from measure import HOP, RATE
from phrases import knows
from sing import load, place

MOST = 15.0  # dB a consonant may lift a band: over a trough of the plain mouth the free one need have none


def change(p, laid, begin, short, seed, many=4, pure=None):
    """[fine frames, 257 bins]: what the consonants and the breath's end do to the voice. `pure`: the plain mouth's numbers
    on the vowel the free voice sings, where that is not the word's own."""
    p = {k: mouth.stretch(v, many) for k, v in p.items()}
    t = begin + torch.arange(len(p["f0"]), device=p["f0"].device) * (HOP // many) / RATE
    soft = mouth.soften(p, laid, t)
    bent = mouth.bend(soft, laid.held, t, short, seed)
    base = {k: mouth.stretch(v, many) for k, v in pure.items()} if pure else p
    unbent = dict(base, first=bent["first"] * 0 + base["freq"][:, 0], clear=0 * t, nasal=0 * t, nose=bent["nose"], swallow=bent["swallow"])
    grid = torch.linspace(0, RATE / 2, 257, device=t.device)[None].clamp(min=20)
    fold = lambda q: singer.tilt(grid, q["tilt"][:, None], RATE).abs()
    gain = mouth.tract(grid, bent, RATE).abs() / mouth.tract(grid, unbent, RATE).abs().clamp(min=1e-9) * fold(soft) / fold(base)
    return gain.clamp(max=10 ** (MOST / 20)) * bent["voice"][:, None]


def sung(voice, who, p, given, laid, begin, short, seed, pure=None):
    f0, level, bright, said = given
    with torch.no_grad():
        y = voice(f0, level, bright, torch.ones_like(f0), said, who)[0]
        gain = change(p, laid, begin, short, seed, pure=pure)
        y = singer.filtered(torch.cat([y, y.new_zeros(max(0, len(p["f0"]) * HOP - len(y)))])[: len(p["f0"]) * HOP], gain, HOP // 4)
        # The voice's own breath is in `y`: here only the h's.
        _, air, rush, out, _ = mouth.render(dict(p, air=p["air"] * 0 - 300), laid, begin, RATE, HOP, short=short, usual=words.BESIDE, seed=seed, parts=True)
    return (y + air + rush + out).cpu().numpy()


def nearest(said):
    """The nearest of the five vowels the voices learned, for each frame's mixture; from one to the next in 60 ms."""
    one = np.eye(5)[said.argmax(1)]
    bell = np.hanning(15)[1:-1] / np.hanning(15).sum()
    return np.stack([np.convolve(np.pad(x, 6, mode="edge"), bell, "valid") for x in one.T], 1)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("score", type=Path)
    ask.add_argument("out", type=Path)
    for name in ("voice", "mouth", "performer", "shared"):
        ask.add_argument(f"--{name}", required=True)
    ask.add_argument("--ipa", default=HERE.parents[2] / "assets/data/sounds/ipa.toml")
    ask.add_argument("--trial", type=Path)
    ask.add_argument("--who", default=words.SOPRANOS)
    ask.add_argument("--manner", default="vibrato")
    ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--up", type=int, default=0)
    ask.add_argument("--plain", action="store_true")
    ask.add_argument("--heat", type=float, default=1.0)
    ask.add_argument("--breath", type=float, default=0.0)
    ask.add_argument("--beyond", action="store_true", help="sing also what lies outside the lessons, as keys over 80")
    ask.add_argument("--with", dest="others", help="the scores of the others who sing, with commas")
    ask.add_argument("--among", default="trio", choices=words.together.RULES["vibrato"])
    ask.add_argument("--nearest", action="store_true", help="the free voice sings only the five vowels it learned, and the plain mouth bends them to the word's")
    ask = ask.parse_args()
    torch.cuda.set_per_process_memory_fraction(0.1)
    breaths, left = words.scored(ask.score, ask.others, ask.among, ask.who, ask.seed)
    breaths = signs.lay(breaths, signs.Table(ask.ipa, ask.trial))
    for laid in breaths:
        laid.notes = [[a, b, k + ask.up] for a, b, k in laid.notes]
    lips = words.Singer(ask.mouth, ask.shared, ask.who, beyond=ask.beyond)
    voice, singers = (lips.voice, None) if ask.plain else load(ask.voice)
    who = place(ask.who, singers) if singers else lips.who
    voice.stray, voice.heat, voice.breath = 0.0, ask.heat, ask.breath
    net = open_net(ask.performer, len(knows(np.array([[0, 50, 60.0]]), 50, "ah", ask.manner)[0][0]), "cpu")
    x = np.zeros(int((breaths[-1].end + 0.8) * RATE))
    tensor = lambda y: torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")[None]
    for k, laid in enumerate(breaths):
        begin, key, level, bright, said = words.curves(laid, net, ask.who, ask.manner, ask.seed + k, left[k])
        torch.manual_seed(ask.seed + k)
        p = lips.numbers(key, level, bright, said)
        pure = None
        if ask.nearest:
            near = nearest(said)
            pure = lips.numbers(key, level + (said - near) @ lips.usual[:, 0], bright + (said - near) @ lips.usual[:, 1], near)
        given = [tensor(440 * 2 ** ((key - 69) / 12)), tensor(np.maximum(level + said @ lips.usual[:, 0], -34)), tensor(bright + said @ lips.usual[:, 1]), tensor(near if ask.nearest else said)]
        if getattr(voice, "more", None):
            given[3] = tensor(words.shares(laid, begin + np.arange(len(said)) * HOP / RATE, voice.more))
        y = sung(voice, who, p, given, laid, begin, lips.short, ask.seed + k, pure)
        assert np.isfinite(y).all(), "the voice is no number"
        at = int(begin * RATE)
        y, at = y[max(-at, 0) :], max(at, 0)
        x[at : at + len(y)] += y[: len(x) - at]
    words.heard(x, breaths)
    words.write(ask.out, x, notes=[n for b in breaths for n in b.notes])
    print(ask.out.name, f"{len(x) / RATE:.1f} s")


if __name__ == "__main__":
    main()
