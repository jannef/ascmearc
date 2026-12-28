"""python people.py LIST: what real singers' sound gives by the same measures, into people.json.

A line of LIST, with tabs: a sound's path; a singer; `words` or `held`; and where there are any, its marks, a JSON of [sign, from, to].
Which recordings they are stays outside the repository; singers are numbered. Figures are thinned to 400 a singer and kind, 60 a name of
marked.py and periods.py, but all singers are kept: a bar is always a spread between people."""
import collections
import json
import pathlib
import sys
from multiprocessing import Pool

import numpy as np

import breaks
import edges
import hisses
import marked
import noise
import periods
from sound import RATE, read

HERE = pathlib.Path(__file__).parent
HISS = [*hisses.NAMES, "front", "long", "tail", "after 45", "closed", "unrest"]
NOISE = ["key", "seconds", "wander", "level", *noise.NAMES]


def of(line):
    path, singer, kind, *marks = line.rstrip("\n").split("\t")
    sound = read(path)
    if sound is None:
        return None
    words = kind == "words"
    marks = json.loads(pathlib.Path(marks[0]).read_text()) if marks else None
    return singer, words, len(sound.x) / RATE, breaks.find(sound), noise.find(sound), hisses.find(sound) if words else [], edges.find(sound) if words else ([], []), (marked.find(sound, marks) if marks else []) + periods.find(sound)


def plain(v):
    return None if v is None or np.isnan(v) else round(float(v), 1 if abs(v) >= 5 else 2)


def main():
    lines = open(sys.argv[1]).readlines()
    with Pool(2) as pool:
        found = [r for r in pool.imap(of, lines, chunksize=4) if r]
    singers = collections.defaultdict(list)
    for r in found:
        singers[r[0]].append(r)
    rng, out = np.random.default_rng(1), {}
    thin = lambda rows, most=400: [rows[i] for i in sorted(rng.permutation(len(rows))[:most])]
    for number, (_, takes) in enumerate(sorted(singers.items()), 1):
        _, words, seconds, b, n, h, e, m = zip(*takes)
        spoken = sum(s for s, w in zip(seconds, words) if w)
        b, n, h, up, holes, m = (sum(z, []) for z in (b, n, h, [x[0] for x in e], [x[1] for x in e], m))
        of_kind = lambda kind: [[plain(o[k]) for k in HISS] for o in h if o["kind"] == kind]
        names = collections.defaultdict(list)
        for o in m:
            names[o["name"]].append(plain(o["value"]))
        out[f"{number:02}"] = dict(takes=len(takes), seconds=round(sum(seconds)), words=round(spoken), breaks=len(b), hisses=len(of_kind("hiss")), stops=len(of_kind("stop")),
                                   hiss=thin(of_kind("hiss")), stop=thin(of_kind("stop")), noise=thin([[plain(o[k]) for k in NOISE] for o in n]), unlike=plain(hisses.unlike(h)),
                                   up=[plain(edges.fastest(up, spoken, k, "up")) for k in range(5)], down=[plain(edges.fastest(up, spoken, k, "down")) for k in range(5)],
                                   deep=[plain(edges.deepest(holes, spoken, k)) for k in range(5)], marked={k: thin(v, 60) for k, v in sorted(names.items())})
    (HERE / "people.json").write_text(json.dumps(dict(hiss=HISS, noise=NOISE, singers=out), separators=(",", ":"), ensure_ascii=False) + "\n")
    print(len(found), "of", len(lines), "sounds,", len(out), "singers")


if __name__ == "__main__":
    main()
