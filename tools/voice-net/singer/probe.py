"""What no recording can judge, since none holds it: vowels gliding, and voices between two singers.

    python probe.py CHECKPOINT SHARED OUT [--pairs f1:f6 f3:f5 ...]

- Glide: a held note with vibrato on "ah", "ee", "ooh", a quarter of a second from one to the next, at
  two pitches. `way`: the length of the spectrum's way (dB in 40 mel bands, every 10 ms) over the
  straight one between the vowels; 1 is straight. `jump`: the largest step of 10 ms over the whole.
  `vibrato alone`: both for the same stretch without a glide, which is what they are to be read against.
- Between: the same note in eleven places from one singer to the other: `way` and `jump` again, and how
  much is no partial (`measure.scratch`) in the middle and at both ends.
"""
import argparse
import csv
import json
import pathlib

import soundfile
import torch

import hybrid
import measure
from measure import HOP, RATE
from sing import load, place, usual


def held(key, seconds, level, bright, vowels):
    """One note, straight for 0.4 s, then with vibrato."""
    t = torch.arange(int(seconds * RATE) // HOP, device="cuda") * HOP / RATE
    swell = ((t - 0.4) / 0.4).clamp(0, 1)
    f0 = 440 * 2 ** ((key - 69 + 0.45 * swell * torch.sin(2 * torch.pi * 5.6 * t)) / 12)
    rise = -40 * (1 - (t / 0.06).clamp(max=1)) - 40 * ((t - seconds + 0.1) / 0.1).clamp(min=0)
    shares = torch.zeros(len(t), 5, device="cuda")
    shares[:, vowels[0][1]] = 1
    for at, vowel in vowels[1:]:
        x = ((t - at) / 0.25).clamp(0, 1)
        x = (x * x * (3 - 2 * x))[:, None]
        shares = shares * (1 - x) + torch.eye(5, device="cuda")[vowel] * x
    return [x[None].float() for x in (f0, level + rise, torch.full_like(t, bright), torch.ones_like(t), shares)]


def way(bands):
    """The way's length over the straight one, and its largest step over the whole."""
    steps = (bands[1:] - bands[:-1]).square().mean(-1).sqrt()
    straight = (bands[-1] - bands[0]).square().mean().sqrt()
    return round(float(steps.sum() / straight), 2), round(float(steps.max() / straight), 2)


def main():
    parser = argparse.ArgumentParser()
    for name in ("checkpoint", "shared", "out"):
        parser.add_argument(name)
    parser.add_argument("--pairs", nargs="*", default=["f1:f6", "f3:f5", "f6:f8", "f1:m3"])
    a = parser.parse_args()
    torch.cuda.set_per_process_memory_fraction(0.12)
    out, shared = pathlib.Path(a.out), pathlib.Path(a.shared)
    out.mkdir(parents=True, exist_ok=True)
    voice, singers = load(a.checkpoint)
    rows = {r["id"]: r for r in csv.DictReader(open(shared / "split.csv"))}

    def sing(who, given):
        hybrid.known(*given[:4])
        torch.manual_seed(1)
        with torch.no_grad():
            return voice(*given, place(who, singers), start=torch.zeros(1, device="cuda"))[0]

    middle = lambda who: [float(x) for x in usual(shared, rows, who, "ah")]
    for who in ("f6", "f1,f3,f5"):
        for key in (62, 72):
            y = sing(who, held(key, 3.0, *middle(who), [(0, 0), (1.0, 2), (2.0, 4)]))
            soundfile.write(out / f"glide_{who.replace(',', '')}_{key}.wav", y.cpu().numpy(), RATE)
            bands = measure.smooth(measure.bands(y, size=2048), 9)[::2]
            legs = [way(bands[int(at * 100) : int((at + 0.35) * 100)]) for at in (0.95, 1.95)]
            # The vibrato alone moves the bands: the same stretch with no glide, over the glide's straight way.
            y = sing(who, held(key, 3.0, *middle(who), [(0, 0)]))
            plain = measure.smooth(measure.bands(y, size=2048), 9)[::2][95:130]
            walked = (plain[1:] - plain[:-1]).square().mean(-1).sqrt()
            straight = (bands[130] - bands[95]).square().mean().sqrt()
            alone = [round(float(x / straight), 2) for x in (walked.sum(), walked.max())]
            print("glide", who, key, "ah-ee way, jump", legs[0], "ee-ooh", legs[1], "vibrato alone", alone, flush=True)
    for pair in a.pairs:
        one, other = pair.split(":")
        made, noise = [], []
        for k in range(11):
            who = f"{one}:{10 - k},{other}:{k}"
            y = sing(who, held(67, 2.0, *middle(who), [(0, 0)]))
            made.append(measure.bands(y[RATE // 2 : 3 * RATE // 2]).mean(0))
            if k in (0, 5, 10):
                noise.append(measure.scratch(y))
                soundfile.write(out / f"between_{one}_{other}_{k}.wav", y.cpu().numpy(), RATE)
        print("between", pair, "way, jump", way(torch.stack(made)), "no partial, dB", json.dumps(noise), flush=True)


if __name__ == "__main__":
    main()
