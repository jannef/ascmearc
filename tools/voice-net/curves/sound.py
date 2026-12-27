"""The synth sings: by its own rules, or the curves given; and what is measured of that sound.

    sound.py XTASK PATCH SHARED PART OUT [--only f] [--curves RUN | --curves real] [--heat 1.0] [--seed 1]

For each breath of PART: OUT/<breath>.wav (48 kHz) and OUT/<breath>.npz (x: the curves heard in it, as
`phrases.py` has them, for `judge.py --also`). XTASK is the built `xtask`, PATCH its `FILE.toml:ID`.
"""

import argparse
import multiprocessing
import subprocess
from pathlib import Path

import numpy as np

import measure
from judge import frames
from phrases import STEP, VOWELS, load, tidy

LEAST = -45.0  # dB: silence, as a ramp has it


def song_of(phrase, curved):
    """The tool's phrase. A performance begins a little before its first note, and ends after its last."""
    on = [note[0] for note in phrase.notes]
    end = phrase.notes[-1, 1]
    if curved:
        on[0], end = max(on[0] - 4, 0), len(phrase.now) * STEP - 1
    vowel = VOWELS[int(phrase.score[0, -10 - len(VOWELS) : -10].argmax())]
    notes = ", ".join(f"[{a / 100:.3f}, {key:.3f}]" for a, key in zip(on, phrase.notes[:, 2]))
    return f'notes = [{notes}]\nend = {end / 100:.3f}\nvowel = "{"ah" if vowel == "song" else vowel}"\nsays = []\nloud = []\n'


def curves_of(phrase, x):
    """The tool's lines: seconds, key, dB, dB of brightness, 100 a second."""
    x = frames(x)
    # Silence before the first note and after the last.
    x[: max(int(phrase.notes[0, 0]) - 4, 1), 1] = LEAST
    x[-1, 1] = LEAST
    # A consonant's hiss is 40 dB brighter than a vowel, and no vowel of ours becomes one.
    x[:, 2] = np.clip(x[:, 2], -12, 12)
    return "\n".join(f"{k / 100:.2f},{a:.4f},{b:.3f},{c:.3f}" for k, (a, b, c) in enumerate(x)) + "\n"


def render(xtask, patch, song, out, curves=None):
    """Sings it; the tool's words when it fails."""
    out = Path(out)
    out.with_suffix(".toml").write_text(song)
    words = [xtask, "voice", "phrase", patch, out.with_suffix(".toml"), out]
    if curves is not None:
        out.with_suffix(".csv").write_text(curves)
        words.append(out.with_suffix(".csv"))
    done = subprocess.run([str(w) for w in words], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if done.returncode:
        raise RuntimeError(done.stderr)


def heard(wav, phrase, singer="f"):
    """The curves of a rendered breath on the phrase's own steps."""
    data = measure.measure(measure.read(wav), singer)
    # Sung in no room there is true silence, which no recording has.
    whole = np.zeros(len(data["key"]), bool)
    whole[int(phrase.notes[0, 0]) : int(phrase.notes[-1, 1])] = True
    x = tidy(data, 0.0, whole[: len(data["key"])], phrase.notes)
    count = len(phrase.now) * STEP
    x = np.pad(x, ((0, max(0, count - len(x))), (0, 0)), mode="edge")[:count]
    return x.reshape(-1, STEP, 3).mean(1).astype(np.float32)


def job(args):
    xtask, patch, phrase, x, out = args
    wav = out / f"{phrase.id}.wav"
    song = song_of(phrase, x is not None)
    render(xtask, patch, song, wav, None if x is None else curves_of(phrase, x))
    now, asked = heard(wav, phrase), x
    if x is not None:
        # The partials' way through the formants moves loudness and brightness too, which the curves
        # already hold: what was heard too much is asked for less, once.
        a, b = (int(v) // STEP for v in (phrase.notes[0, 0] + 2, phrase.notes[-1, 1] - 2))
        asked = x.copy()
        # A breath may be louder than the take's middle: only the movement is compared.
        off = (x - now)[a:b, 1:]
        asked[a:b, 1:] += np.clip(off - np.median(off, 0), -8, 8)
        render(xtask, patch, song, wav, curves_of(phrase, asked))
        now = heard(wav, phrase)
    np.savez_compressed(out / f"{phrase.id}.npz", x=now, **({} if x is None else {"asked": asked}))


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("xtask")
    ask.add_argument("patch")
    ask.add_argument("shared")
    ask.add_argument("part")
    ask.add_argument("out", type=Path)
    ask.add_argument("--only", default="f")
    ask.add_argument("--like", default="", help="only breaths with this in their name")
    ask.add_argument("--curves")
    ask.add_argument("--heat", type=float, default=1.0)
    ask.add_argument("--seed", type=int, default=1)
    ask = ask.parse_args()
    ask.out.mkdir(parents=True, exist_ok=True)
    phrases = [p for p in load(ask.shared, {ask.part}, ask.only) if ask.like in p.id]
    if ask.curves == "real":
        curves = [p.curves for p in phrases]
    elif ask.curves:
        from judge import open_net, perform

        curves = perform(open_net(ask.curves, phrases[0].score.shape[1], "cpu"), phrases, ask.seed, ask.heat, "cpu")
    else:
        curves = [None] * len(phrases)
    with multiprocessing.get_context("spawn").Pool(4) as pool:
        pool.map(job, [(ask.xtask, ask.patch, p, x, ask.out) for p, x in zip(phrases, curves)])


if __name__ == "__main__":
    main()
