"""python verdicts.py VERDICTS.json [--write]: which measure agrees with what was heard. --write keeps the counts in heard.json for report.py.

The files and what was said of them stay outside the repository. VERDICTS.json is a list; its files lie beside it, without .wav:
{"said": "...", "about": [the beginnings of measures' names that ought to hear it, [] for all], and one of
 "order": [best, ..., worst] | "fault": file, "at": [s, ...] or left out | "fine": file, "at": [...]; "recording": file, for beside.py}
`about` is set down before the figures are read, or a measure will always be found that agrees. Where nobody said what the fault was (about
[] and no order), a measure that finds nothing has not been contradicted: `can't tell`.

A measure's figure of a file is the share of its places outside people's bounds (for breaks and edges: how many beyond people's most).
order  agrees where the worse of two neighbours has more of them by two standard errors, against where the better has
fault  agrees where there are more than people's 1 in 10 by two standard errors, or, with times, where it finds a place within 0.15 s of them
       oftener than by chance (1 in 20); against where 20 places or more show nothing
fine   the other way round
All else is `can't tell`. By chance alone some 1 in 40 answers agree."""
import argparse
import json
import pathlib
from multiprocessing import Pool

import numpy as np
from scipy.stats import binom

import beside
import edges
import hisses
import noise
import report
from pieces import voices
from sound import read

HERE = pathlib.Path(__file__).parent
NEAR = 0.15  # s


def places(path):
    """{measure: (how many places, the times of those outside, how many outside are even)} of one file, and its seconds."""
    book = json.loads((HERE / "people.json").read_text())
    spread, singers, out = report.spreads(book), book["singers"], {}
    voice = report.Voice(voices(path)[0][""])
    found, tens = voice.found, voice.seconds / 10
    most = max(60 * s["breaks"] / s["seconds"] for w, s in singers.items() if w not in report.TICKING)
    out["breaks a minute"] = (None, [b["at"] for b in found["breaks"]], most * voice.seconds / 60)
    for way in ("up", "down"):
        for k, name in enumerate(edges.NAMES):
            top = max(s[way][k] for s in singers.values() if s["words"])
            out[f"edges: {name} {way}"] = (None, [e["at"] for e in found["edges"] if e["band"] == k and e["way"] == way and e["fast"] > top], tens)
    deepest = [min(s["deep"][k] for s in singers.values() if s["words"]) for k in range(len(edges.NAMES))]
    for k, name in enumerate(edges.NAMES):
        out[f"holes: {name}"] = (None, [h["at"] for h in found["holes"] if h["band"] == k and h["bottom"] <= deepest[k]], tens)

    def shares(name, rows, bars):
        kept = [(o["at"], v, b) for (o, v), b in zip(rows, bars) if b is not None and np.isfinite(v)]
        out[name] = (len(kept), [t for t, v, b in kept if not b[0] <= v <= b[2]], 0.1 * len(kept))

    for kind, names in (("hiss", book["hiss"]), ("stop", book["hiss"]), ("noise", noise.NAMES)):
        for name in names:
            keys = [round(o["key"]) if kind == "noise" else None for o in found[kind]]
            bars = {key: report.bar(kind, name, spread, key) for key in set(keys)}
            shares(f"{kind}: {name}", [(o, o[name]) for o in found[kind]], [bars[key] for key in keys])
    for name in {o["name"] for o in found["marked"]}:
        own = [np.array(s["marked"][name], float) for s in singers.values() if len(s["marked"].get(name, [])) >= 3]
        if len(own) >= report.FEW and not name.endswith(("let go", "run together")):
            rows = [(o, o["value"]) for o in found["marked"] if o["name"] == name]
            shares(name, rows, [report.together(own)] * len(rows))
    return path, (out, voice.seconds)


def more(a, b):
    """1 where the second has more outside than the first, -1 the other way, 0 where it can't be told."""
    (found, seconds), (found2, seconds2) = a, b
    if found[0] is None:
        x, y, error = len(found[1]) / seconds, len(found2[1]) / seconds2, np.sqrt(max(len(found[1]), 1) / seconds**2 + max(len(found2[1]), 1) / seconds2**2)
    else:
        if min(found[0], found2[0]) < 5:
            return 0
        x, y = ((len(f[1]) + 1) / (f[0] + 2) for f in (found, found2))
        error = np.sqrt(x * (1 - x) / found[0] + y * (1 - y) / found2[0])
    return int(np.sign(y - x)) if abs(y - x) > 2 * error else 0


def faulty(found, seconds, at):
    """1 where it finds a fault, -1 where it finds none though it could, 0 where it can't be told."""
    count, times, even = found
    if at:
        chance = 1 - np.exp(-len(times) * 2 * NEAR / seconds)
        hits = sum(any(abs(t - u) <= NEAR for u in times) for t in at)
        return 1 if hits and binom.sf(hits - 1, len(at), chance) < 0.05 else -1 if not hits and times else 0
    if len(times) > even + 2 * np.sqrt(max(even, 1) * (0.9 if count else 1)):
        return 1
    return -1 if count is None or count >= 20 else 0


def closer(folder, files, recording):
    """beside.py's two for neighbours in an order: does the worse lie farther, does it leave the bar farther?"""
    real = read(folder / (recording + ".wav"))
    found = [beside.pieces(read(folder / (f + ".wav")), real) for f in files]
    out = {"beside: distance": [], "beside: movement": []}
    for (a, m), (b, n) in zip(found, found[1:]):
        size = min(len(a), len(b))
        off = b[:size] - a[:size]
        out["beside: distance"].append(int(np.sign(off.mean())) if abs(off.mean()) > 2 * off.std() / np.sqrt(size / 5) else 0)
        far = [max(beside.BAR[0] - v, v - beside.BAR[1], 0) for v in (m, n)]
        out["beside: movement"].append(int(np.sign(far[1] - far[0])) if abs(far[1] - far[0]) > 0.2 else 0)
    print("  " + "; ".join(f"{f}: distance {d.mean():.2f}, movement {m:+.1f}" for f, (d, m) in zip(files, found)))
    return out


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("verdicts", type=pathlib.Path)
    parser.add_argument("--write", action="store_true")
    a = parser.parse_args()
    said, folder = json.loads(a.verdicts.read_text()), a.verdicts.parent
    files = sorted({f for v in said for f in v.get("order", [v.get("fault", v.get("fine"))])})
    with Pool(2) as pool:
        found = {pathlib.Path(p).stem: r for p, r in pool.imap(places, [str(folder / (f + ".wav")) for f in files])}
    heard = {}
    for v in said:
        print(f"\n{v['said']}")
        answers = {}
        names = sorted(set.intersection(*(set(found[f][0]) for f in v.get("order", [v.get("fault", v.get("fine"))]))))
        for name in names:
            if v["about"] and not name.startswith(tuple(v["about"])):
                continue
            if "order" in v:
                answers[name] = [more((found[f][0][name], found[f][1]), (found[g][0][name], found[g][1])) for f, g in zip(v["order"], v["order"][1:])]
            else:
                file = v.get("fault", v.get("fine"))
                answers[name] = [faulty(found[file][0][name], found[file][1], v.get("at")) * (1 if "fault" in v else -1)]
                if ("fine" in v and v.get("at") and not found[file][0][name][1]) or ("fault" in v and not v["about"] and answers[name] == [-1]):
                    answers[name] = [0]
        if "order" in v and "recording" in v:
            answers |= closer(folder, v["order"], v["recording"])
        for name, all_ in answers.items():
            count = heard.setdefault(name, [0, 0, 0])
            for one in all_:
                count[(0, 1, 2)[0 if one > 0 else 1 if one < 0 else 2]] += 1
        for word, sign in (("agree", 1), ("against", -1)):
            print(f"  {word}: " + (", ".join(n + (f" ({all_.count(sign)} of {len(all_)})" if len(all_) > 1 else "") for n, all_ in sorted(answers.items()) if sign in all_) or "none"))
        print(f"  can't tell: {sum(all_.count(0) for all_ in answers.values())} of {sum(map(len, answers.values()))} answers")
    print("\nmeasure: agrees, against, can't tell")
    for name, (yes, no, dumb) in sorted(heard.items(), key=lambda h: (h[1][1] - h[1][0], h[0])):
        print(f"  {name:58} {yes:3} {no:3} {dumb:3}")
    if a.write:
        (HERE / "heard.json").write_text(json.dumps(dict(sorted(heard.items())), ensure_ascii=False, indent=0).replace("[\n", "[").replace(",\n", ", ").replace("\n]", "]").replace('], "', '],\n"') + "\n")
