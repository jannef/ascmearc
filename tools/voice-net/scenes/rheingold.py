"""The Rhinemaidens' scene, bars 1 to 32, for the ear: the reference every later version is heard against (`rheingold.toml`).

    python rheingold.py sing NAME OUT.wav --keep DIR --performer RUN --shared SHARED [--colour 0.5]     one maid; needs the card
    python rheingold.py mix DIR ORCHESTRA.wav OUT.wav          DIR/<name>.wav of all three; a second file beside OUT holds the voices alone

ORCHESTRA.wav is `cargo xtask music --wav` of `rheingold_rhinemaidens`, without words. The scores in `rheingold/` are `cargo xtask sung`'s,
with 0.3 s before the first bar and two breaths of ours (0.17 s) at the end of Woglinde's bars 2 and 4.
"""
import argparse
import json
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / d) for d in ("words", "singer", "curves")]

import numpy as np
import soundfile

RECIPE = tomllib.loads((HERE / "rheingold.toml").read_text())
MIX = RECIPE["mix"]
NAMES = list(MIX["seat"])


def sing(ask):
    import csv

    import torch

    import hybrid
    import signs
    import sung_words
    import words
    from judge import open_net
    from measure import HOP, RATE
    from phrases import knows
    from sing import OURS, load, place, usual

    maid, seed = OURS[ask.name], RECIPE["seed"]
    torch.cuda.set_per_process_memory_fraction(0.1)
    bound, numbers = hybrid.known, words.Singer.numbers
    size = maid.get("size", 1.0)

    def known(f0, level, bright, voiced):
        """The lessons end at key 80, where Woglinde's A flat lies: the key alone may stand up to 1.2 over it, for the vibrato."""
        top = float((69 + 12 * torch.log2(f0 / 440)).quantile(0.98))
        assert top <= 81.2, top
        bound(f0.clamp(max=440 * 2 ** ((80 - 69) / 12)), level, bright, voiced)

    def smaller(self, *a):
        """`free` lowers all its resonances by the size: the plain mouth's too."""
        p = numbers(self, *a)
        return p | {"freq": p["freq"] / size}

    hybrid.known, words.Singer.numbers = known, smaller
    score = lambda name: HERE / "rheingold" / f"{name}.txt"
    others = ",".join(str(score(n)) for n in NAMES if n != ask.name)
    breaths, left = words.scored(score(ask.name), others, RECIPE["among"], maid["performer"], seed)
    breaths = signs.lay(breaths, signs.Table(HERE.parents[2] / "assets/data/sounds/ipa.toml", HERE.parent / "words/trial.toml"))
    lips = words.Singer(ask.keep / f"{RECIPE['mouth']}.pt", ask.shared, maid["who"])
    rows = {r["id"]: r for r in csv.DictReader(open(ask.shared / "split.csv"))}
    own = np.array([usual(ask.shared, rows, maid.get("usual", maid["who"]), v) for v in signs.VOWELS])
    own[:, 1] = np.clip(own[:, 1] + maid.get("bright", 0), -18.2, -5.5)
    lips.usual = own
    voice, singers = load(ask.keep / f"{RECIPE['voice']}.pt")
    who = place(maid["who"], singers)
    voice.net.size, voice.stray, voice.heat, voice.breath = size, 0.0, 1.0, maid.get("breath", 0.0)
    net = open_net(ask.performer, len(knows(np.array([[0, 50, 60.0]]), 50, "ah", RECIPE["manner"])[0][0]), "cpu")
    tensor = lambda y: torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")[None]
    x = np.zeros(int((breaths[-1].end + 0.8) * RATE))
    for k, laid in enumerate(breaths):
        begin, key, level, bright, said = words.curves(laid, net, maid["performer"], RECIPE["manner"], seed + k, left[k])
        torch.manual_seed(seed + k)
        p = lips.numbers(key, level, bright, said)
        given = [440 * 2 ** ((key - 69) / 12), np.maximum(level + said @ own[:, 0], -34), bright + said @ own[:, 1], said]
        colour = dict(OURS["colour"], share=ask.colour)
        y = sung_words.sung(voice, who, p, [tensor(g) for g in given], laid, begin, lips.short, seed + k, colour=colour)
        assert np.isfinite(y).all(), "the voice is no number"
        at = int(begin * RATE)
        y, at = y[max(-at, 0) :], max(at, 0)
        x[at : at + len(y)] += y[: len(x) - at]
    words.heard(x, breaths)
    words.write(ask.out, x, notes=[n for b in breaths for n in b.notes])
    ask.out.with_suffix(".json").write_text(json.dumps([[n[:2] for n in b.notes] for b in breaths]))


R = 48000
COMBS = ((0.02531, 0.02694, 0.02896, 0.03075, 0.03381, 0.03667), (0.02617, 0.02789, 0.02953, 0.03183, 0.03469, 0.03593))
ALLPASS = ((0.01261, 0.00773, 0.00510), (0.01193, 0.00811, 0.00467))


def hall(x, size=2.5, decay=2.2, damp=5000.0, wet=0.5):
    """The game's hall."""
    from scipy.signal import fftconvolve, lfilter

    def room(combs, passes):
        s = 1 - np.exp(-2 * np.pi * damp / R)
        hit = np.zeros(3 * R)
        hit[0], out, power = 1, 0, 0
        for c in combs:
            d = max(round(c * size * R), 1)
            f = 10 ** (-3 * (d / R) / decay)
            power += 1 / (1 - f * f)
            b, a = np.zeros(d + 1), np.zeros(d + 1)
            b[d], a[0], a[1] = s, 1, -(1 - s)
            a[d] -= s * f
            out = out + lfilter(b, a, hit)
        for c in passes:
            d = max(round(c * size * R), 1)
            b, a = np.zeros(d + 1), np.zeros(d + 1)
            b[0], b[d], a[0], a[d] = -0.5, 1, 1, -0.5
            out = lfilter(b, a, out)
        return wet / np.sqrt(power) * out

    middle = x.mean(1)
    return x + np.sqrt(0.5) * np.column_stack([fftconvolve(middle, room(c, a))[: len(middle)] for c, a in zip(COMBS, ALLPASS)])


def lufs(x):
    """Loudness and true peak."""
    with tempfile.TemporaryDirectory() as folder:
        test = Path(folder) / "x.wav"
        soundfile.write(test, x, R, subtype="FLOAT")
        told = subprocess.run(["ffmpeg", "-nostdin", "-i", test, "-af", "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True).stderr
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", told)[-1]), float(re.findall(r"Peak:\s+(-?[\d.]+) dBFS", told)[-1])


def mix(ask):
    lead, end = MIX["lead"], 2.0 * MIX["bars"]
    n = int((end + lead + 3) * R)
    orchestra = np.zeros((n, 2))
    x, rate = soundfile.read(ask.orchestra, frames=n - int(lead * R))
    assert rate == R, "the orchestra has another rate"
    orchestra[int(lead * R) :][: len(x)] = x
    voices, sung = {}, np.zeros(n, bool)
    for name in NAMES:
        x, rate = soundfile.read(ask.voices / f"{name}.wav", frames=n)
        assert rate == R
        x = np.pad(x, (0, n - len(x)))
        angle = (MIX["seat"][name] + 1) * np.pi / 4
        voices[name] = np.column_stack([x * np.cos(angle), x * np.sin(angle)]) * np.sqrt(2)
        for notes in json.loads((ask.voices / f"{name}.json").read_text()):
            sung[int(notes[0][0] * R) : int(notes[-1][1] * R)] = True
    # First the three together to their place over the orchestra, then one who would fall under it.
    gain = 10 ** ((lufs(orchestra[sung])[0] + MIX["over"] - lufs(sum(voices.values())[sung])[0]) / 20)
    voice = sum(x * gain * 10 ** (MIX["gain"][name] / 20) for name, x in voices.items())

    def finished(x):
        x = hall(x)[: int((end + lead) * R)].copy()
        a, b = int(0.1 * R), int(MIX["fade"] * R)
        x[:a] *= np.linspace(0, 1, a)[:, None] ** 2
        x[-b:] *= np.cos(np.linspace(0, np.pi / 2, b))[:, None] ** 2
        return x

    files = {ask.out: finished(orchestra + voice), ask.out.with_stem(ask.out.stem + "_voices_alone"): finished(voice)}
    told = {path: lufs(x) for path, x in files.items()}
    aim = np.floor(2 * min(MIX["loudness"], *(MIX["peak"] - peak + loud for loud, peak in told.values()))) / 2
    for path, x in files.items():
        soundfile.write(path, x * 10 ** ((aim - told[path][0]) / 20), R, subtype="PCM_24")
        print(path.name, f"{aim:.1f} LUFS")


def main():
    ask = argparse.ArgumentParser()
    do = ask.add_subparsers(required=True)
    one = do.add_parser("sing")
    one.add_argument("name", choices=NAMES)
    one.add_argument("out", type=Path)
    one.add_argument("--keep", type=Path, required=True, help="where the networks' .pt files lie")
    one.add_argument("--performer", required=True)
    one.add_argument("--shared", type=Path, required=True)
    one.add_argument("--colour", type=float, default=RECIPE["colour"])
    one.set_defaults(do=sing)
    all_ = do.add_parser("mix")
    all_.add_argument("voices", type=Path)
    all_.add_argument("orchestra", type=Path)
    all_.add_argument("out", type=Path)
    all_.set_defaults(do=mix)
    ask = ask.parse_args()
    ask.do(ask)


if __name__ == "__main__":
    main()
