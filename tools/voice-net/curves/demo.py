"""One phrase for the ear: the synth plain, with the network's curves, and with a real take's.

    demo.py XTASK PATCH SHARED BREATHS OUT NAME [--run RUN] [--who f1+f4+f7] [--manner M] [--vowel ah] [--seed 1]

BREATHS: `<take>#2-4`, sung one after the other in the take's own time. Without --run it is sung plainly; with
`--run real` by the take's own curves. OUT/NAME.wav: 48 kHz, one channel, -22 LUFS, no hall; and NAME.csv, its
curves (seconds, key, dB, dB of brightness).
"""

import argparse
import re
import subprocess
import tempfile
from pathlib import Path

import numpy as np
import torch
from scipy.io import wavfile

from judge import frames, open_net, perform
from phrases import SINGERS, STEP, knows, load
from sound import job

RATE = 48000


def loudness(path):
    done = subprocess.run(["ffmpeg", "-nostdin", "-i", path, "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True)
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", done.stderr)[-1])


def main():
    ask = argparse.ArgumentParser()
    for name in ("xtask", "patch", "shared", "breaths", "out", "name"):
        ask.add_argument(name)
    ask.add_argument("--run")
    ask.add_argument("--who", default="f1+f2+f3+f4+f6+f7+f9")
    ask.add_argument("--manner")
    ask.add_argument("--vowel", default="ah")
    ask.add_argument("--seed", type=int, default=1)
    ask = ask.parse_args()
    take, span = ask.breaths.split("#")
    first, last = (int(k) for k in (span.split("-") * 2)[:2])
    phrases = [p for p in load(ask.shared, {"train", "val", "test"}) if p.id in [f"{take}#{k}" for k in range(first, last + 1)]]
    phrases.sort(key=lambda p: p.begin)
    for p in phrases:
        p.score = knows(p.notes, len(p.now) * STEP, ask.vowel, ask.manner or take.split("_", 2)[2])[0]
    curves = [None] * len(phrases)
    if ask.run == "real":
        curves = [p.curves for p in phrases]
    elif ask.run:
        net = open_net(ask.run, phrases[0].score.shape[1], "cpu")
        who = net.who(torch.tensor([SINGERS.index(s) for s in ask.who.split("+")])).mean(0, keepdim=True).detach()
        curves = perform(net, phrases, ask.seed, 1.0, "cpu", who)
    start = phrases[0].begin
    sum_ = np.zeros(int((phrases[-1].begin - start + len(phrases[-1].now) / 50 + 1.5) * RATE))
    lines = []
    with tempfile.TemporaryDirectory() as folder:
        for p, x in zip(phrases, curves):
            job((ask.xtask, ask.patch, p, x, Path(folder)))
            _, wav = wavfile.read(Path(folder) / f"{p.id}.wav")
            wav = wav.reshape(len(wav), -1)[:, 0]
            wav = wav / (np.iinfo(wav.dtype).max if wav.dtype.kind == "i" else 1.0)
            at = int((p.begin - start + 0.1) * RATE)
            sum_[at : at + len(wav)] += wav
            heard = frames(np.load(Path(folder) / f"{p.id}.npz")["x"])
            lines += [f"{p.begin - start + 0.1 + k / 100:.2f},{a:.3f},{b:.2f},{c:.2f}" for k, (a, b, c) in enumerate(heard)]
        test = Path(folder) / "test.wav"
        wavfile.write(test, RATE, (0.1 * sum_ / np.abs(sum_).max()).astype(np.float32))
        gain = 0.1 / np.abs(sum_).max() * 10 ** ((-22 - loudness(test)) / 20)
    sum_ *= gain
    assert np.abs(sum_).max() < 0.98, "it would clip"
    Path(ask.out).mkdir(parents=True, exist_ok=True)
    wavfile.write(Path(ask.out) / f"{ask.name}.wav", RATE, np.round(sum_ * 32767).astype(np.int16))
    (Path(ask.out) / f"{ask.name}.csv").write_text("seconds,key,level,brightness\n" + "\n".join(lines) + "\n")
    print(ask.name, "peak", round(float(20 * np.log10(np.abs(sum_).max())), 1), "dB,", round(len(sum_) / RATE, 1), "s")


if __name__ == "__main__":
    main()
