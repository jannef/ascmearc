"""How the pitch goes through a sung consonant: when it steps to the next note, and how far it dips where the note stays.

    steps.py ALIGNED ALIGNED_TOO MATERIAL SPLIT.csv [--who f]  |  steps.py ours OUT.wav...
"""

import argparse
import collections
import csv
import json
from pathlib import Path

import numpy as np

from ends import KIND
from measure import level_and_bright, pitch, read

VOWEL = "aɑɛeəiɪoɔuʊʌæɜ"


def pairs(sounds):
    """(vowel, consonant, vowel) with nothing between."""
    for a, c, b in zip(sounds, sounds[1:], sounds[2:]):
        if a["ipa"][0] in VOWEL and b["ipa"][0] in VOWEL and c["ipa"][0] not in VOWEL and abs(a["to"] - c["at"]) < 0.03 and abs(c["to"] - b["at"]) < 0.03:
            if min(a["to"] - a["at"], b["to"] - b["at"]) > 0.18:
                yield a, c, b


def of(files):
    one, two, material, split = files[0]
    where = {r["id"]: r["file"] for r in csv.DictReader(open(split))}
    for file in files[1]:
        a, b = (json.loads((Path(d) / file).read_text()) for d in (one, two))
        a_, b_ = ([s for s in x["sounds"] if s["ipa"]] for x in (a, b))
        if a["use"] == "train" and [s["ipa"] for s in a_] == [s["ipa"] for s in b_]:
            sure = {id(s) for s, o in zip(a_, b_) if abs(s["at"] - o["at"]) < 0.04 and abs(s["to"] - o["to"]) < 0.04}
            yield read(Path(material) / where[Path(file).stem]), [p for p in pairs(a_) if id(p[1]) in sure]


def ours(files):
    for file in files:
        found = []
        for breath in json.loads(Path(file).with_suffix(".json").read_text()):
            held, on = breath["consonants"], [n[0] for n in breath["notes"]]
            for k, (p, at, to) in enumerate(held):
                if (k == 0 or held[k - 1][2] < at - 0.2) and (k + 1 == len(held) or held[k + 1][1] > to + 0.2) and on[0] < at < on[-1]:
                    found.append(({"at": at - 0.3, "to": at}, {"ipa": p, "at": at, "to": to}, {"at": to, "to": to + 0.3}))
        yield read(file), found


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("files", nargs="+")
    ask.add_argument("--who", default="f")
    ask = ask.parse_args()
    if ask.files[0] == "ours":
        each = ours(ask.files[1:])
    else:
        each = of((ask.files, sorted(p.name for p in Path(ask.files[0]).glob(f"{ask.who}*.json"))))
    stay, step = collections.defaultdict(list), collections.defaultdict(list)
    grid = np.linspace(-0.5, 1.5, 9)
    for x, found in each:
        key, _ = pitch(x, level_and_bright(x)[0], 80, 1200)
        for a, c, b in found:
            cut = lambda s, e: key[int(s * 100) : max(int(e * 100), int(s * 100) + 1)]
            before, after = np.nanmedian(cut(max(a["at"], a["to"] - 0.25), a["to"] - 0.04)), np.nanmedian(cut(b["at"] + 0.06, min(b["to"], b["at"] + 0.3)))
            if not np.isfinite(before + after):
                continue
            long = c["to"] - c["at"]
            at = np.round(100 * (c["at"] + grid * long)).astype(int).clip(0, len(key) - 1)
            kind = KIND.get(c["ipa"], c["ipa"])
            if abs(after - before) < 0.6:
                stay[kind].append(100 * (key[at] - (before + (after - before) * grid.clip(0, 1))))
            elif 1.2 < abs(after - before) < 8:
                step[kind + (" up" if after > before else " down")].append((key[at] - before) / (after - before))
    print("share of the consonant's time   ", "".join(f"{g:7.2f}" for g in grid))
    for name, found, many in ("the note stays: cents off it", stay, 1), ("the note changes: share of the step", step, 100):
        print(name)
        for kind, all_ in sorted(found.items()):
            if len(all_) >= 4:
                x = np.stack(all_)
                print(f"   {kind:16}{len(x):4}         ", "".join(f"{many * np.nanmedian(v):7.0f}" if np.isfinite(v).mean() > 0.4 else "      -" for v in x.T))


if __name__ == "__main__":
    main()
