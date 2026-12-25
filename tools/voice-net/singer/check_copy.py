"""Step 1: the copy against the Rust singer (`cargo xtask voice phrase`, whose binary is an argument).

    python check_copy.py XTASK OUT_DIR

Still numbers: 40 singers drawn at random, over five vowels and eight pitches. Moving ones: a low-pass
sweep, a loudness ramp, and vowels gliding. The first 30 partials are measured in both sounds by the
same least squares, and compared in dB. Criterion, fixed beforehand: within 1 dB (the worst partial
not 60 dB under the strongest) on at least 95 % of the partials.
"""
import json
import math
import pathlib
import random
import subprocess
import sys

import numpy as np
import soundfile
import torch

import singer

ROWS = {
    "ah": [[800, 0, 80], [1150, -4, 90], [2800, -20, 120], [3500, -36, 130], [4950, -60, 140]],
    "ooh": [[325, 0, 50], [700, -12, 60], [2530, -30, 170], [3500, -40, 180], [4950, -64, 200]],
    "oh": [[450, 0, 70], [800, -9, 80], [2830, -16, 100], [3500, -28, 130], [4950, -55, 135]],
    "eh": [[400, 0, 60], [1600, -24, 80], [2700, -30, 120], [3300, -35, 150], [4950, -60, 200]],
    "ee": [[350, 0, 50], [1700, -20, 100], [2700, -30, 120], [3700, -36, 150], [4950, -60, 200]],
}
KEYS = [48, 53, 57, 60, 64, 69, 74, 79]
RATE = 48000
# What the loader takes for numbers a patch leaves out (`Tract::PLAIN`).
OVER, APART, UPPER, SPREAD = 1.05, 1.25, 1.45, 0.7


def patch(x):
    dips = ", ".join(f"{{ freq = {f}, gain = {g}, q = {q} }}" for f, g, q in x["dips"])
    low = x["lowpass"]
    low = low if not isinstance(low, tuple) else f"{{ from = {low[0]}, to = {low[1]}, over = 1.0 }}"
    return f"""
[[sound]]
id = "x"
root = "A4"
[[sound.layer]]
wave = "glottal"
freq = 440.0
duty = {x["open"]}
attack = 0.02
decay = 0.1
lowpass = {low}
breath = {{ level = {x.get("air", -60)}, centre = 3000, q = 0.5 }}
highpass = {x["highpass"]}
formants = [{dips}]
singer = {{ part = "alto", vowel = "ah", ring = {x["ring"]}, top = {x["top"]}, mouth = 0, tuning = 0, late = 0, swell = 0.5, waver = 0, size = {x["size"]}, width = {x["width"]}, life = {{ level = 0, tilt = 0, open = 0, pitch = 0, vibrato = 0, puff = {x.get("puff", 0)} }}, glottis = {{ round = {x["round"]}, tilt = {x["tilt"]}, tone = {x.get("tone", 1)} }} }}
"""


def shape(vowel, x, hertz):
    """`Throat::sing`: the vowel's row in this mouth, on this note."""
    f = np.array(ROWS[vowel], float)
    f[:, 0] *= x["size"]
    f[:, 2] *= x["width"]
    f[0, 0] = max(f[0, 0], OVER * hertz)
    f[1, 0] = max(f[1, 0], APART * f[0, 0])
    f[2:, 1] += x["ring"]
    upper = UPPER * f[4, 0]
    return np.vstack([f, [upper, x["top"], SPREAD * upper]])


def numbers(x, song, frames):
    t = np.arange(frames) / singer.FRAMES
    ease = lambda s: np.clip(s, 0, 1) ** 2 * (3 - 2 * np.clip(s, 0, 1))
    hertz = 440 * 2 ** ((song["key"] - 69) / 12)
    rows = np.array(ROWS[song["vowel"]], float)[None].repeat(frames, 0)
    for at, vowel, over in song["says"]:
        rows += (np.array(ROWS[vowel], float) - rows) * ease((t - at) / over)[:, None, None]
    shaped = []
    for row in rows:
        ROWS["now"] = row
        shaped.append(shape("now", x, hertz))
    shaped = np.array(shaped)
    lowpass = x["lowpass"]
    if isinstance(lowpass, tuple):
        lowpass = lowpass[0] * (lowpass[1] / lowpass[0]) ** np.clip(t, 0, 1)
    # The player plays a sound in the middle at half its power on each side.
    gain = np.full(frames, -10 * math.log10(2))
    for (a, x0), (b, x1) in zip(song["loud"], song["loud"][1:]):
        inside = (t >= a) & (t < b)
        gain[inside] += (x0 + (x1 - x0) * ease((t - a) / (b - a)))[inside]
    full = lambda v: torch.tensor(np.broadcast_to(v, t.shape).copy(), dtype=torch.float32)
    return {
        "f0": full(hertz), "gain": full(gain), "open": full(x["open"]), "round": full(x["round"]),
        "tilt": full(x["tilt"]), "lowpass": full(lowpass), "highpass": full(x["highpass"]),
        "air": full(x.get("air", -60)), "air_centre": full(3000.0), "puff": full(x.get("puff", 0)),
        "freq": torch.tensor(shaped[:, :, 0], dtype=torch.float32),
        "level": torch.tensor(shaped[:, :, 1], dtype=torch.float32),
        "width": torch.tensor(shaped[:, :, 2], dtype=torch.float32),
        "dip": torch.tensor(x["dips"], dtype=torch.float32)[None].repeat(frames, 1, 1),
    }


def partials(x, hertz, at, span=0.06, count=30):
    """dB of the first partials around `at` seconds: least squares on sines, Hann-weighted."""
    half = int(span * RATE / 2)
    i = np.arange(-half, half)
    piece = x[int(at * RATE) + i]
    count = min(count, int(0.42 * RATE / hertz))
    angle = 2 * np.pi * hertz * i[:, None] / RATE * np.arange(1, count + 1)
    base = np.hstack([np.cos(angle), np.sin(angle)])
    weight = np.hanning(len(i))[:, None]
    fit = np.linalg.lstsq(base * weight, piece * weight[:, 0], rcond=None)[0]
    return 10 * np.log10(fit[:count] ** 2 + fit[count:] ** 2 + 1e-14)


def draw(rng, moving):
    x = {
        "open": rng.uniform(0.3, 0.9), "round": rng.uniform(-0.8, 1.5), "tilt": rng.uniform(0, 20),
        "ring": rng.uniform(-6, 12), "top": rng.uniform(-60, -20), "size": rng.uniform(0.85, 1.3),
        "width": rng.uniform(0.8, 3.5), "lowpass": rng.uniform(3000, 16000),
        "highpass": rng.uniform(20, 300),
        "dips": [[rng.uniform(600, 5000), rng.uniform(-15, 6), rng.uniform(1, 4)] for _ in range(2)],
    }
    x = {k: round(v, 4) if isinstance(v, float) else v for k, v in x.items()}
    song = {"key": rng.choice(KEYS), "vowel": rng.choice(list(ROWS)[:5]), "says": [], "loud": []}
    if moving:
        x["lowpass"] = (x["lowpass"], round(rng.uniform(3000, 16000), 1))
        song["says"] = [(0.2, rng.choice(list(ROWS)[:5]), 0.5), (0.8, rng.choice(list(ROWS)[:5]), 0.3)]
        song["loud"] = [(0.0, 0.0), (0.4, -6.0), (1.2, 0.0)]
    return x, song


def main(xtask, out):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    rng = random.Random(4391)

    def both(x, song, end=1.4):
        (out / "p.toml").write_text(patch(x))
        says = [[at, vowel, over] for at, vowel, over in song["says"]]
        (out / "s.toml").write_text(
            f"notes = [[0.0, {song['key']}.0]]\nend = {end}\nvowel = \"{song['vowel']}\"\n"
            f"says = {json.dumps(says)}\nloud = {json.dumps(song['loud'])}\n"
        )
        wav = str(out / "rust.wav")
        subprocess.run([xtask, "voice", "phrase", f"{out}/p.toml:x", f"{out}/s.toml", wav], check=True)
        return soundfile.read(wav)[0], numbers(x, song, int(end * singer.FRAMES) - 20)

    result = {"breath alone, dB by band (copy less Rust)": []}
    for _ in range(6):
        x, song = draw(rng, False)
        x |= {"tone": 0, "air": -10, "puff": round(rng.random(), 2)}
        rust, p = both(x, song, 6.0)
        level = []
        for sound in (rust, singer.render(p, RATE, parts=True)[1].numpy()):
            power = np.abs(np.fft.rfft(sound[RATE : 5 * RATE])) ** 2
            edges = [300, 1000, 2500, 5000, 10000]
            bin = lambda f: int(f * 4)
            level.append([10 * np.log10(power[bin(a) : bin(b)].sum()) for a, b in zip(edges, edges[1:])])
        result["breath alone, dB by band (copy less Rust)"].append(np.round(np.subtract(*level[::-1]), 2).tolist())
    for kind, times in (("still", [0.5]), ("moving", [0.3, 0.45, 0.6, 0.9, 1.1])):
        off, by_partial = [], [[] for _ in range(30)]
        for case in range(40):
            x, song = draw(rng, kind == "moving")
            rust, p = both(x, song)
            ours = singer.render(p, RATE).numpy()
            hertz = 440 * 2 ** ((song["key"] - 69) / 12)
            for at in times:
                a, b = partials(rust, hertz, at), partials(ours, hertz, at)
                heard = a > a.max() - 60
                for k in np.flatnonzero(heard):
                    by_partial[k].append(b[k] - a[k])
                off += list((b - a)[heard])
                if np.abs((b - a)[heard]).max() > 1:
                    print(kind, case, at, song["key"], song["vowel"], np.round((b - a)[heard][:12], 1))
        off = np.array(off)
        result[kind] = {
            "partials": len(off), "mean dB": off.mean(), "median |dB|": np.median(abs(off)),
            "95 % |dB|": np.quantile(abs(off), 0.95), "worst |dB|": abs(off).max(),
            "share within 1 dB": (abs(off) <= 1).mean(),
        }
    print(json.dumps(result, indent=1, default=float))


if __name__ == "__main__":
    torch.set_num_threads(4)
    with torch.no_grad():
        main(*sys.argv[1:])
