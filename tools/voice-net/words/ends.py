"""How sung words end: level, brightness, harmonicity, and pitch around the end of the last vowel, by what follows it.

    ends.py labelled METADATA.jsonl WAVS [--count 150] [--inside]       songs labelled by hand (phones: ARPAbet)
    ends.py songs ALIGNED ALIGNED_TOO MATERIAL SPLIT.csv [--who f] songs aligned twice by align.py
    ends.py ours OUT.wav...                                        our own, with the .json words.py writes

Medians, against the vowel's own middle; seconds are after the vowel's end. Prints a table for each last sound.
"""

import argparse
import collections
import csv
import json
import math
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(1, str(HERE.parent / "curves"))

import numpy as np

from measure import RATE, level_and_bright, pitch, read

AT = [-0.3, -0.2, -0.15, -0.1, -0.05, -0.025, 0, 0.025, 0.05, 0.075, 0.1, 0.15, 0.2, 0.3, 0.4]
FULL = "aa ah ax ae eh er ey ay oy ow aw ao ih iy uw uh rr".split()
QUIET = "SP exh q AP".split()
KIND = {k: name for name, all_ in {"m n ng l": "m n ng l m̩ ŋ", "b d g": "b d g ɡ", "t k p": "t k p tʃ", "z v": "z v dh ð", "s f sh": "s f sh th ʃ θ", "ts ks": ""}.items() for k in all_.split()}


def fine(x):
    """Level and brightness, 400 times a second, through a window of 12 ms."""
    n, hop = 512, RATE // 400
    x = np.pad(x, (n // 2, n))
    part = np.lib.stride_tricks.sliding_window_view(x, n)[::hop] * np.hanning(n)
    power = np.abs(np.fft.rfft(part)) ** 2
    hertz = np.fft.rfftfreq(n, 1 / RATE)
    db = lambda a, b: 10 * np.log10(power[:, (hertz >= a) & (hertz < b)].sum(1) + 1e-9)
    return db(60, 12000), db(1500, 12000) - db(60, 1500)


def of(x, start, end, low, high):
    """One vowel from `start` to `end` seconds and what follows it."""
    a, b = max(int((end - 0.45) * RATE), 0), int((end + 0.5) * RATE)
    part = np.pad(x[a:b], (0, max(b - len(x), 0)))
    level, bright = fine(part)
    slow = level_and_bright(part)[0]
    key, harm = pitch(part, slow, low, high)
    zero = end - a / RATE
    core = slice(int((max(start + 0.08, end - 0.3) - a / RATE) * 400), int((end - 0.08 - a / RATE) * 400))
    where = np.array(AT) + zero
    get = lambda y, rate: np.interp(where, np.arange(len(y)) / rate, y, left=np.nan)
    core_key = slice(core.start // 4, core.stop // 4)
    near = np.nanmedian(key[core_key]) if np.isfinite(key[core_key]).any() else np.nan
    index = np.clip(np.round(where * 100).astype(int), 0, len(key) - 1)
    return np.stack([get(level, 400) - np.median(level[core]), get(bright, 400) - np.median(bright[core]), harm[index], 100 * (key[index] - near)])


def labelled(metadata, wavs, count, inside):
    rows = [json.loads(line) for line in open(metadata)]
    rows = [r for r in rows if r["language"] == "en"]
    np.random.default_rng(1).shuffle(rows)
    seen = collections.Counter()
    for r in rows:
        said, long = r["ph_seq"].split(), [float(x) for x in r["ph_dur"].split()]
        at = np.concatenate([[0], np.cumsum(long)])
        full = [k for k, p in enumerate(said) if p in FULL]
        for k in full if inside else full[-1:]:
            after = []
            for p in said[k + 1 :]:
                if p in QUIET or p in FULL:
                    break
                after.append(p)
            rest = said[k + 1 + len(after)] if k + 1 + len(after) < len(said) else "SP"
            if (rest in FULL) != inside or len(after) > 1 or long[k] < 0.25:
                continue
            kind = KIND.get(after[0], None) if after else ("vowel, breath" if rest == "exh" else "vowel, " + rest)
            if kind is None or seen[kind] >= count:
                continue
            seen[kind] += 1
            name = re.sub(r"[^A-Za-z0-9_#+-]", "_", f"{r['speaker']}_{r['take']}")
            yield kind, long[k + 1] if after else 0.0, of(read(Path(wavs) / f"{name}.wav"), at[k], at[k + 1], 75, 600)


def songs(one, two, material, split, who, inside):
    """The songs `align.py` aligned with two nets, where the two agree within 40 ms; no words of the test part."""
    rows = {r["id"]: r for r in csv.DictReader(open(split))}
    for file in sorted(Path(one).glob(f"{who}*.json")):
        a, b = (json.loads((Path(d) / file.name).read_text()) for d in (one, two))
        row = rows[file.stem]
        if a["use"] != "train" or [s["ipa"] for s in a["sounds"] if s["ipa"]] != [s["ipa"] for s in b["sounds"] if s["ipa"]]:
            continue
        other = [s for s in b["sounds"] if s["ipa"]]
        sure = [s | {"sure": abs(s["at"] - o["at"]) < 0.04 and abs(s["to"] - o["to"]) < 0.04} for s, o in zip([s for s in a["sounds"] if s["ipa"]], other)]
        x = read(Path(material) / row["file"])
        vowel = lambda s: s["ipa"][0] in "aɑɛeəiɪoɔuʊʌæɜ"
        for k, s in enumerate(sure):
            if not vowel(s) or s["to"] - s["at"] < 0.2:
                continue
            after = []
            while k + 1 + len(after) < len(sure) and not vowel(sure[k + 1 + len(after)]) and sure[k + 1 + len(after)]["at"] - sure[k + len(after)]["to"] < 0.03:
                after.append(sure[k + 1 + len(after)])
            last = after[-1] if after else s
            nearest = sure[k + 1 + len(after)]["at"] if k + 1 + len(after) < len(sure) else math.inf
            if (nearest - last["to"] < 0.03) != inside or len(after) > 1 or not all(z["sure"] for z in [s, *after]) or not after and inside:
                continue
            kind = KIND.get(after[0]["ipa"], after[0]["ipa"]) if after else "vowel"
            yield kind, last["to"] - s["to"], of(x, s["at"], s["to"], 90, 1200)


def ours(files):
    for file in files:
        x = read(file)
        for breath in json.loads(Path(file).with_suffix(".json").read_text()):
            on = breath["notes"][-1][0]
            after = [c for c in breath["consonants"] if c[1] > on]
            end = after[0][1] if after else breath["notes"][-1][1]
            yield KIND.get(after[-1][0], after[-1][0]) if after else "vowel", after[-1][2] - end if after else 0.0, of(x, on, end, 120, 1200)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("what", choices=["labelled", "songs", "ours"])
    ask.add_argument("files", nargs="+")
    ask.add_argument("--count", type=int, default=150)
    ask.add_argument("--who", default="f", help="songs: whose names begin so")
    ask.add_argument("--inside", action="store_true", help="before another vowel, not before a rest")
    ask = ask.parse_args()
    found = collections.defaultdict(list)
    each = {"labelled": lambda: labelled(*ask.files, ask.count, ask.inside), "songs": lambda: songs(*ask.files, ask.who, ask.inside), "ours": lambda: ours(ask.files)}
    for kind, long, x in each[ask.what]():
        found[kind].append((long, x))
    print("s after the vowel's end ", "".join(f"{1000 * t:7.0f}" for t in AT))
    for kind, all_ in sorted(found.items()):
        x = np.stack([x for _, x in all_])
        print(f"-- {kind}: {len(all_)}; what follows lasts {1000 * np.median([a for a, _ in all_]):.0f} ms")
        for name, k in ("level dB", 0), ("bright dB", 1), ("harmonic", 2), ("cents", 3):
            row = [np.nanmedian(c) if np.isfinite(c).mean() > 0.4 else np.nan for c in x[:, k].T]
            print(f"   {name:21}", "".join(f"{v:7.2f}" if k == 2 else f"{v:7.0f}" for v in row))


if __name__ == "__main__":
    main()
