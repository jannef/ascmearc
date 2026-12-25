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
from scipy.io import wavfile
from scipy.signal import butter, sosfiltfilt

from judge import frames, open_net, perform
from phrases import STEP, knows, load
from sing import SOPRANOS, blend
from sound import job

RATE = 48000


def loudness(path):
    done = subprocess.run(["ffmpeg", "-nostdin", "-i", path, "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True)
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", done.stderr)[-1])


def part(phrase, x, use, smooth):
    """Some of a performance's curves, or all of them smoothed."""
    x, sung = x.copy(), x[:, 1] > -25
    if smooth:
        x = sosfiltfilt(butter(2, smooth, fs=100 / STEP, output="sos"), x, axis=0).astype(np.float32)
    if "key" not in use:
        k = np.searchsorted(phrase.notes[:, 0], np.arange(len(x)) * STEP, "right") - 1
        x[:, 0] = phrase.notes[np.maximum(k, 0), 2]
    if "level" not in use:
        x[sung, 1] = np.median(x[sung, 1])
    if "bright" not in use:
        x[:, 2] = np.median(x[sung, 2])
    return x


def main():
    ask = argparse.ArgumentParser()
    for name in ("xtask", "patch", "shared", "breaths", "out", "name"):
        ask.add_argument(name)
    ask.add_argument("--run")
    ask.add_argument("--who", default=SOPRANOS)
    ask.add_argument("--manner")
    ask.add_argument("--vowel", default="ah")
    ask.add_argument("--seed", type=int, default=1)
    ask.add_argument("--use", default="key,level,bright", help="the curves that move; the others stand still")
    ask.add_argument("--smooth", type=float, default=0.0, help="Hz: nothing faster stays in the curves")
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
        curves = perform(net, phrases, ask.seed, 1.0, "cpu", blend(net, ask.who))
    curves = [x if x is None else part(p, x, ask.use.split(","), ask.smooth) for p, x in zip(phrases, curves)]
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
