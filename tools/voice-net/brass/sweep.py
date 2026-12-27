"""Does a sound network hiss somewhere? Held notes of one of the game's artists, key by key, at two loudnesses and five brightnesses: how many dB the noise between the partials lies under them.

    sweep.py CHECKPOINT-rest.pt ARTISTS.toml ID FROM TO [STEP] [--vowels 01234] [--band 1200 6000]

An average over notes hides a fault that sits on three keys (README, "Held back after all"). `hiss.py` holds the answer against the real player and against what our pieces ask.
"""

import argparse
import sys
import tomllib
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), *(str(HERE.parent / d) for d in ("clarinet", "instruments", "curves"))]
import calm  # noqa: E402  # isort: skip
import torch  # noqa: E402
import voice as instrument  # noqa: E402

LOUD, BRIGHT, QUIET = (-6, 2), (-6, 0, 3, 6, 9), 60


def under(y, f0, low, high):
    """dB from the noise between the partials up to the partials, in a held stretch of sound."""
    f = np.fft.rfftfreq(1 << 17, 1 / instrument.RATE)
    power = np.abs(np.fft.rfft(y * np.hanning(len(y)), 1 << 17)) ** 2
    far, band = np.abs(f - np.maximum(np.round(f / f0), 1) * f0), (f > low) & (f < high)
    return 10 * np.log10(power[band & (far < min(20, 0.15 * f0))].mean() / power[band & (far > 0.3 * f0)].mean())


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("checkpoint")
    ask.add_argument("artists")
    ask.add_argument("id")
    ask.add_argument("keys", type=int, nargs="+")
    ask.add_argument("--vowels", default="0")
    ask.add_argument("--band", type=float, nargs=2, default=(1200, 6000))
    ask.add_argument("--low", type=float, nargs=4, metavar=("KEY", "KEY", "BREATH", "CALM"), help="laid on by hand below the first key, nothing above the second: dB on the breath, how much of the moving chance")
    ask = ask.parse_args()
    who = next(a for a in tomllib.loads(Path(ask.artists).read_text())["artist"] if a["id"] == ask.id)
    voice, _, _ = calm.load(ask.checkpoint)
    seats = next(p for name, p in voice.net.named_parameters() if name.endswith("trunk.who.weight"))
    with torch.no_grad():
        seats[0] = torch.tensor(who["voice"], dtype=seats.dtype)
    voice.net.size = who.get("size", 1.0)
    if ask.low:
        low, high, breath, chance = ask.low
        voice.beyond = {"breath": [[low, breath], [high, 0.0]], "calm": [[low, chance], [high, 1.0]], "lift": [[low, 0.0], [high, 0.0]]}
    rate, n = instrument.RATE, int(1.4 * instrument.RATE) // instrument.HOP
    share = torch.zeros(1, seats.shape[0])
    share[0, 0] = 1
    sung = torch.ones(1, n, dtype=torch.bool)
    sung[:, :QUIET] = sung[:, -QUIET:] = False
    print(f"# {ask.id}: the noise's distance under the partials, dB; brighter than usual by", " ".join(f"{b:+d}" for b in BRIGHT))
    for v in map(int, ask.vowels):
        vowel = torch.zeros(1, n, instrument.hybrid.VOWELS)
        vowel[..., v] = 1
        level, bright = who["usual"][v]
        for loud in LOUD:
            for key in range(ask.keys[0], ask.keys[1] + 1, *ask.keys[2:]):
                f0, row = 440 * 2 ** ((key - 69) / 12), []
                for b in BRIGHT:
                    told = torch.where(sung, torch.tensor(level + loud), torch.tensor(-34.0))
                    y = instrument.play(voice, [torch.full((1, n), f0), told, torch.full((1, n), bright + b), sung, vowel, share], 1).numpy().ravel()
                    row.append(under(y[int(0.5 * rate) : int(1.1 * rate)], f0, *ask.band))
                print(f"vowel {v} loud {loud:+d} key {key} ", " ".join(f"{x:4.0f}" for x in row), flush=True)


if __name__ == "__main__":
    main()
