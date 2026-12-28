"""python report.py FILE... [--from S --to S] [--places]: every measure of each file or render's KEY, side by side, beside real singers.

FILE is a sound (with FILE.marks.json beside it where the signs' places are known) or a KEY (pieces.py). The bar is always the spread of people
(people.json): for single hisses, stops, notes, and signs the middle 90 %, each singer counting alike, noise among notes within three semitones;
for what a voice has one figure of, the least and the most of all singers. `here` is a file's middle, then how many of its places lie under
and over people's. UNPROVED stands where a measure has not passed prove.py or too few people have been measured.
What each measure is, its units, and what it doesn't see: the heads of breaks.py, edges.py, hisses.py, marked.py, noise.py, periods.py."""
import argparse
import json
import pathlib

import numpy as np

import beside
import breaks
import edges
import hisses
import marked
import noise
import periods
from pieces import voices
from sound import RATE, read

HERE = pathlib.Path(__file__).parent
LOW, HIGH = 0.05, 0.95
KEYS = 3  # semitones to each side, for noise
TICKING = ("22",)  # a recording with 68 ticks a minute, a third of them where nobody sings, most of them 38 dB under the voice: no bar for breaks
FEW = 5  # singers: under so many a bar is no spread of people
UNPROVED = set(json.loads((HERE / "unproved.json").read_text())) if (HERE / "unproved.json").exists() else set()

HEARD = json.loads((HERE / "heard.json").read_text()) if (HERE / "heard.json").exists() else {}  # verdicts.py: agrees, against, can't tell


def spreads(book, without=None):
    """The figures of all singers but one, with weights that make each singer count alike."""
    out = {}
    for kind in ("hiss", "stop", "noise"):
        rows = [np.array(s[kind], float) for w, s in book["singers"].items() if w != without and s[kind]]
        out[kind] = (np.concatenate(rows), np.concatenate([np.full(len(r), 1 / max(len(r), 10)) for r in rows]), book["noise" if kind == "noise" else "hiss"])
    return out


def bounds(v, weight):
    """People's 5th, 50th, and 95th part in a hundred, or None where there are under 20."""
    ok = np.isfinite(v)
    if ok.sum() < 20:
        return None
    order = np.argsort(v[ok])
    share = np.cumsum(weight[ok][order])
    return np.interp(np.array([LOW, 0.5, HIGH]) * share[-1], share, v[ok][order])


def together(singers):
    """The bounds of several singers' figures, each singer counting alike."""
    return bounds(np.concatenate(singers), np.concatenate([np.full(len(v), 1 / len(v)) for v in singers]))


def bar(kind, name, spread, key=None):
    rows, weight, names = spread[kind]
    near = np.ones(len(rows), bool) if key is None else np.abs(rows[:, names.index("key")] - key) <= KEYS
    return bounds(rows[near, names.index(name)], weight[near])


def outside(kind, name, rows, spread):
    """The share of a singer's figures, as people.json has them, outside the others' bounds."""
    names, out = spread[kind][2], []
    bars = {}
    for r in rows:
        value = r[names.index(name)]
        key = round(r[names.index("key")]) if kind == "noise" else None
        if value is None:
            continue
        if key not in bars:
            bars[key] = bar(kind, name, spread, key)
        if bars[key] is not None:
            out.append(not bars[key][0] <= value <= bars[key][2])
    return float(np.mean(out)) if out else None


class Voice:
    """All that is found in one singer of one file."""

    def __init__(self, pieces):
        self.seconds = sum(len(s.x) for s, _, _ in pieces) / RATE
        self.clipped = sum(s.clipped for s, _, _ in pieces)
        self.found = {k: [] for k in ("breaks", "hiss", "stop", "noise", "edges", "holes", "marked")}
        for sound, at, marks in pieces:
            put = lambda kind, rows: self.found[kind].extend({**r, "at": r["at"] + at} for r in rows)
            put("breaks", breaks.find(sound))
            swells = hisses.find(sound)
            put("hiss", [h for h in swells if h["kind"] == "hiss"])
            put("stop", [h for h in swells if h["kind"] == "stop"])
            put("noise", noise.find(sound))
            fast, deep = edges.find(sound)
            put("edges", fast)
            put("holes", deep)
            put("marked", (marked.find(sound, marks) if marks else []) + periods.find(sound))


def label(file):
    return "/".join(pathlib.Path(file).with_suffix("").parts[-2:])


def cells(values, bars, at, places):
    """`middle, under/over of all`, and where the outer ones are"""
    some = [(v, b, t) for v, b, t in zip(values, bars, at) if b is not None and np.isfinite(v)]
    if not some:
        return "-", ""
    under, over = [t for v, b, t in some if v < b[0]], [t for v, b, t in some if v > b[2]]
    show = lambda sign, z: f" {sign} " + " ".join(f"{t:.2f}" for t in z[:12]) + (f" and {len(z) - 12} more" if len(z) > 12 else "") if z else ""
    return f"{np.median([v for v, _, _ in some]):.3g}, {len(under)}/{len(over)} of {len(some)}", (show("under at", under) + show("over at", over)) if places else ""


def table(columns, book, places):
    """columns: {a file's name: Voice}"""
    spread, singers = spreads(book), book["singers"].values()
    spoken = [s for s in singers if s["words"]]
    lines = []

    def line(name, people, here, where=("",)):
        mark = " UNPROVED" if any(name == u or name.startswith(u + ":") or name.startswith(u + " ") for u in UNPROVED) else ""
        heard = HEARD.get(name.split(", once in 10 s")[0].split(" UNPROVED")[0])
        mark += "" if heard is None else " (agrees with no verdict)" if not heard[0] else " (more verdicts against)" if heard[1] > heard[0] else ""
        lines.append(f"  {name + mark:58} {people:20} | " + " | ".join(f"{h:24}" for h in here))
        lines.extend(f"      {n}:{w}" for n, w in zip(columns, where) if w)

    span = lambda v: f"{min(v):.0f} {np.median(v):.0f} {max(v):.0f}"
    line("seconds measured; samples clipped", "", [f"{v.seconds:.0f}; {v.clipped}" for v in columns.values()])
    for name, kind, own in (("breaks a minute", "breaks", [60 * s["breaks"] / s["seconds"] for w, s in book["singers"].items() if w not in TICKING]), ("hisses found a minute", "hiss", [60 * s["hisses"] / s["words"] for s in spoken]), ("stops found a minute", "stop", [60 * s["stops"] / s["words"] for s in spoken])):
        line(name, span(own), [f"{60 * len(v.found[kind]) / v.seconds:.0f}" for v in columns.values()])
    for way in ("up", "down"):
        for k, name in enumerate(edges.NAMES):
            own = [s[way][k] for s in spoken]
            most = max(own)
            here, where = [], []
            for v in columns.values():
                over = [e for e in v.found["edges"] if e["band"] == k and e["way"] == way and e["fast"] > most]
                here.append(f"{edges.fastest(v.found['edges'], v.seconds, k, way):.1f}, {len(over)} over")
                where.append(" over at " + " ".join(f"{e['at']:.2f} ({e['fast']:.0f})" for e in over[:12]) if places and over else "")
            line(f"edges: {name} {way}, once in 10 s, dB a ms", span(own), here, where)
    for kind, names in (("hiss", book["hiss"]), ("stop", book["hiss"]), ("noise", noise.NAMES)):
        for name in names:
            here, where, seen, bars = [], [], [], {}
            for v in columns.values():
                rows = v.found[kind]
                keys = [round(o["key"]) if kind == "noise" else None for o in rows]
                for key in keys:
                    if key not in bars:
                        bars[key] = bar(kind, name, spread, key)
                each = [bars[key] for key in keys]
                seen += [b for b in each if b is not None]
                h, w = cells([o[name] for o in rows], each, [o["at"] for o in rows], places)
                here.append(h)
                where.append(w)
            if seen:
                line(f"{kind}: {name}", " ".join(f"{q:.0f}" for q in np.median(seen, 0)), here, where)
    line("hisses' unlikeness, dB", span([s["unlike"] for s in singers if s["unlike"] is not None]), ["-" if (u := hisses.unlike(v.found["hiss"])) is None else f"{u:.1f}" for v in columns.values()])
    for name in sorted({o["name"] for v in columns.values() for o in v.found["marked"]}):
        own = [np.array(s["marked"][name], float) for s in singers if len(s["marked"].get(name, [])) >= 3]
        here, where = [], []
        share = name.endswith(("let go", "run together"))
        b = None if share or not own else together(own)
        for v in columns.values():
            rows = [o for o in v.found["marked"] if o["name"] == name]
            values = [o["value"] for o in rows]
            if share:
                here.append(f"{100 * np.mean(values):.0f} % of {len(values)}" if rows else "-")
                where.append("")
            else:
                h, w = cells(values, [b if b is not None else np.array([-np.inf, 0, np.inf])] * len(rows), [o["at"] for o in rows], places)
                here.append(h)
                where.append(w)
        people = "nobody" if not own else " ".join(f"{100 * q:.0f}%" for q in (min(map(np.mean, own)), np.mean([o.mean() for o in own]), max(map(np.mean, own)))) if share else "too few" if b is None else " ".join(f"{q:.2g}" if name.startswith("period") else f"{q:.0f}" for q in b)
        line(name + ("" if len(own) >= FEW else f" UNPROVED ({len(own)} people)"), people, here, where)
    print("\n".join(lines))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="+")
    parser.add_argument("--from", dest="begin", type=float, default=0.0)
    parser.add_argument("--to", dest="end", type=float)
    parser.add_argument("--places", action="store_true", help="tell when each place outside people's is")
    parser.add_argument("--beside", help="the recording that every file copies on the same times: beside.py's distance and movement")
    a = parser.parse_args()
    book = json.loads((HERE / "people.json").read_text())
    files = {}
    for file in a.files:
        files[file], empty = voices(file, a.begin, a.end)
        print(file + (f": {empty} with nothing to measure (nothing over -60 dB)" if empty else ""))
    if a.beside:
        real = read(a.beside, a.begin, a.end)
        print("\nbeside the recording (0 a copy; only with a movement of {} to {} dB does a distance count)".format(*beside.BAR) + "".join(f"; {w} agrees with no verdict" for w in ("distance", "movement") if HEARD.get(f"beside: {w}", [1])[0] == 0))
        for file in a.files:
            distance, movement, counts = beside.scores([read(file, a.begin, a.end)], real)
            print(f"  {label(file):40} movement {movement:+.1f} dB, distance " + (f"{distance:.2f} dB" if counts else f"REFUSED: it {'stands stiller' if movement < 0 else 'moves more'} than a person"))
    for name in sorted({n for f in files.values() for n in f}):
        print(f"\n{name or 'the whole sound'}: people (5 50 95 %, or least, middle, most) | " + " | ".join(label(f) for f in files))
        table({label(f): Voice(v[name]) for f, v in files.items() if name in v}, book, a.places)
