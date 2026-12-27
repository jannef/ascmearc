"""What colour and course consonants have: bands at their middle, and the level over their time, against the vowel
beside them.

    colour.py labelled METADATA.jsonl WAVS | colour.py ours OUT.wav...   [--count 80] [--final] [--save FILE.json]

Between two vowels, or with --final between a vowel and a rest.
"""

import argparse
import collections
import json
import re
from pathlib import Path

import numpy as np

from ends import FULL, QUIET
from measure import RATE, read

EDGES = [60, 250, 500, 1000, 1500, 2000, 3000, 4000, 5000, 6300, 8000, 10000, 12500, 16000]
SAME = {"sh": "ʃ", "zh": "ʒ", "th": "θ", "dh": "ð", "ng": "ŋ", "g": "ɡ", "hh": "h", "r": "ɹ", "y": "j"}


def bands(x, at, n=512):
    """dB of each band and of all, through a window of 12 ms centred at each of `at` seconds."""
    out = []
    for t in np.atleast_1d(at):
        k = int(t * RATE) - n // 2
        part = np.pad(x, (n, n))[max(k + n, 0) : max(k + n, 0) + n]
        power = np.abs(np.fft.rfft(np.pad(part, (0, n - len(part))) * np.hanning(n))) ** 2
        hertz = np.fft.rfftfreq(n, 1 / RATE)
        out.append([power[(hertz >= a) & (hertz < b)].sum() for a, b in zip(EDGES, EDGES[1:])] + [power[(hertz >= 60) & (hertz < 16000)].sum()])
    return 10 * np.log10(np.array(out) + 1e-9)


def study(x, before, start, end, after):
    """One consonant between `start` and `end`; the vowel begins at `before`, the next ends at `after` (or None)."""
    vowels = [np.linspace(max(before, start - 0.25), start - 0.06, 12)] + ([np.linspace(end + 0.06, min(after, end + 0.25), 12)] if after else [])
    loud = np.mean([bands(x, v)[:, -1].mean() for v in vowels])
    middle = bands(x, np.linspace(start + 0.35 * (end - start), start + 0.65 * (end - start), 5))
    course = bands(x, start + np.linspace(-0.2, 1.2, 15) * (end - start))[:, -1]
    late = bands(x, start + np.linspace(0.5, 1.0, 12) * (end - start))
    burst = late[late[:, -1].argmax()]
    return np.concatenate([[1000 * (end - start)], 10 * np.log10((10 ** (middle / 10)).mean(0)) - loud, course - loud, burst - loud])


def labelled(metadata, wavs, count, final):
    rows = [json.loads(line) for line in open(metadata)]
    rows = [r for r in rows if r["language"] == "en"]
    np.random.default_rng(1).shuffle(rows)
    seen = collections.Counter()
    for r in rows:
        said = r["ph_seq"].split()
        at = np.concatenate([[0], np.cumsum([float(x) for x in r["ph_dur"].split()])])
        x = None
        for k in range(1, len(said) - 1):
            p = SAME.get(said[k], said[k])
            if said[k] in FULL + QUIET or said[k - 1] not in FULL or (said[k + 1] not in (QUIET if final else FULL)) or seen[p] >= count:
                continue
            seen[p] += 1
            x = read(Path(wavs) / (re.sub(r"[^A-Za-z0-9_#+-]", "_", f"{r['speaker']}_{r['take']}") + ".wav")) if x is None else x
            yield p, study(x, at[k - 1], at[k], at[k + 1], None if final else at[k + 2])


def ours(files, final):
    for file in files:
        x = read(file)
        for breath in json.loads(Path(file).with_suffix(".json").read_text()):
            held, notes = breath["consonants"], breath["notes"]
            for k, (p, a, b) in enumerate(held):
                alone = (k == 0 or held[k - 1][2] < a - 0.05) and (k + 1 == len(held) or held[k + 1][1] > b + 0.05)
                last = b > notes[-1][1] - 0.02
                if alone and a > notes[0][0] and last == final:
                    # A hand puts the end of a last stop where its breath is gone.
                    b += 0.06 if final and p in "bdɡptk" else 0
                    yield p, study(x, a - 0.3, a, b, None if final else b + 0.3)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("what", choices=["labelled", "ours"])
    ask.add_argument("files", nargs="+")
    ask.add_argument("--count", type=int, default=80)
    ask.add_argument("--final", action="store_true")
    ask.add_argument("--save")
    ask = ask.parse_args()
    found = collections.defaultdict(list)
    for p, x in labelled(*ask.files, ask.count, ask.final) if ask.what == "labelled" else ours(ask.files, ask.final):
        found[p].append(x)
    middle = {p: np.median(x, 0).round(1).tolist() for p, x in sorted(found.items())}
    if ask.save:
        Path(ask.save).write_text(json.dumps(middle, ensure_ascii=False))
    print("          ms |" + "".join(f"{e:6d}" for e in EDGES[:-1]) + "   all |  level from -20 % of its time to 120 % | bands at the loudest of its second half")
    for p, x in middle.items():
        print(f"{p:3}{len(found[p]):4}{x[0]:5.0f} |" + "".join(f"{v:6.0f}" for v in x[1:14]) + f"{x[14]:6.0f} |" + "".join(f"{v:4.0f}" for v in x[15:30]) + " |" + "".join(f"{v:4.0f}" for v in x[30:]))


if __name__ == "__main__":
    main()
