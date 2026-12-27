"""The last round of winds and brass: its lessons and its verdicts. What is asked stands in `../brass/README.md`; `last.sh` runs it all.

    last.py lessons KIND            LAST/net/KIND.pt.0, on the processor; ../singer's Python
    last.py was KIND                the kept song by 8 draws of today's network, on the processor
    last.py patched KIND            today's patch on the kept single notes, for the kinds that have no network yet
    last.py sound NAME KIND LOG [LOG]  one sound network against the bar: a line in LAST/verdicts.txt; ends with 1 if it fails
    last.py better KIND NAME...     the better of the seeds that pass is used, or a person is asked
    last.py control WITH WITHOUT    whether the noise's cure costs the starts a network never learned: two folders of eight draws
    last.py how WITH WITHOUT        whether the performers are told how a note is played: LAST/how
    last.py performer NAME FAMILY   one performer against the bar
    last.py choose FAMILY NAME...   two of three must pass; the middle one by movement is used

ROOT is the training folder (brass/, winds/, clarinet/ in it), LAST the round's own.
"""

import csv
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT, LAST = Path(os.environ.get("ROOT", ".")), Path(os.environ.get("LAST", "last"))
# Each kind: lessons (folder, instrument, how often its music counts), whose single notes, the songs and notes never heard, learned takes for the standing noises, and today's best: network, its lessons, its plays.
RELATED = {"trumpet": ("brass/phrases-m", "flugelhorn", 2), "trombone": ("brass/phrases-m", "baritone", 2)}
SOUND = {
    "clarinet": dict(music=[("clarinet/shared-m", "clarinet", 5)], notes=[("clarinet/more-m", "clarinet")], song="ch41 ch42", kept={"clarinet": "i1_5 i1_11 t1_612 t1_660 t1_1543 t1_1609 t2_3260 t2_3314 t2_7600 t2_7660"}, rest="ch11 ch12",
                     proof="clarinet/proof shared private/list.csv", net="clarinet/net/keep/more-1-10000-rest.pt clarinet/net/more.pt", was="clarinet/d/more-1-1 clarinet/d/notes-new-1", watch="clarinet/net/more-1.csv"),
    "flute": dict(music=[("winds/shared-m", "flute", 5)], notes=[("winds/notes-m", "flute"), ("winds/notes-m", "piccolo")], song="l71", kept={"flute": "lVn5 lIn5 lAn5 lJn5", "piccolo": "kRn5 kVn5"}, rest="l11 l21", proof="winds/proof-flute winds/shared winds/list.csv"),
    "oboe": dict(music=[("winds/shared-m", "oboe", 5), ("winds/shared-m", "english_horn", 5)], notes=[("winds/notes-m", "oboe")], song="o71", other=("english_horn", "e72", "winds/proof-english_horn winds/shared winds/list.csv"), kept={"oboe": "aVn5 aIn5 aMn5"},
                 rest="o11 e12", proof="winds/proof-oboe winds/shared winds/list.csv"),
    "bassoon": dict(music=[], notes=[("winds/notes-m", "bassoon")], song="", kept={"bassoon": "sVn5 sIn5"}, rest="sVn1 sIn1"),
    "horn": dict(music=[("brass/phrases-m", "horn", 5)], notes=[("brass/notes-m", "horn"), ("brass/mute", "horn")], song="h72 h73", kept={"horn": "hVn5 hIn5"}, rest="h12 h13",
                 proof="brass/prooft brass/shared brass/list.csv", net="brass/net/keep/horn-1-10000-rest.pt brass/net/horn.pt", was="brass/d/horn-1-1 brass/d/horn-1-notes", watch="brass/net/horn-1.csv"),
    "trumpet": dict(music=[("brass/phrases-m", "trumpet", 5)], notes=[("brass/notes-m", "trumpet"), ("brass/mute", "trumpet")], song="p71 p72", kept={"trumpet": "pVn5 pIn5 pRn5"}, rest="p11 p12",
                    proof="brass/proof-trumpet brass/phrases brass/kinds-trumpet.csv", net="brass/net/keep/trumpet-1-10000-rest.pt brass/net/trumpet.pt", was="brass/d/trumpet-1 brass/d/trumpet-1-notes", watch="brass/net/trumpet-1.csv"),
    "trombone": dict(music=[("brass/phrases-m", "trombone", 5)], notes=[("brass/notes-m", "trombone")], song="t34", kept={"trombone": "tVn5 tIn5"}, rest="t14 t23",
                     proof="brass/proof-trombone brass/phrases brass/kinds-trombone.csv", net="brass/net/keep/trombone-1-10000-rest.pt brass/net/trombone.pt", was="brass/d/trombone-1 brass/d/trombone-1-notes", watch="brass/net/trombone-1.csv"),
    "tuba": dict(music=[("brass/phrases-m", "tuba", 5)], notes=[("brass/notes-m", "tuba")], song="u74", kept={"tuba": "uVn5 uIn5"}, rest="u14 u24",
                 proof="brass/proof-tuba brass/phrases brass/kinds-tuba.csv", net="brass/net/keep/tuba-1-10000-rest.pt brass/net/tuba.pt", was="brass/d/tuba-1 brass/d/tuba-1-notes", watch="brass/net/tuba-1.csv"),
}
HELD_OUT = {"t34"}  # learned from nowhere, though the lists say so
FAMILY = {
    "winds": dict(shared="brass/shared-w", kinds=["clarinet", "flute", "oboe"], line=("clarinet", ["clarinet/piece/cl.json"], "c1=0.4,cP5=0.3,i1=0.3"), told=[("clarinet", "ch41", "c1=0.5,cP5=0.25,i1=0.25")]),
    "brass": dict(shared="brass/shared-b", kinds=["horn", "trumpet", "trombone", "tuba"], line=("horn", [f"brass/piece/hr{k}.json" for k in range(1, 9)], "h11=0.4,hI=0.3,hV=0.3"),
                  told=[("horn", "h72", "h11=0.5,hI=0.25,hV=0.25"), ("trombone", "t34", "t3=0.4,tV=0.3,tI=0.3")]),
}
WAS_PLAYED = {"horn": "brass/d/perf-horn-1-wide-1", "clarinet": "clarinet/d/perf-n1-1"}  # today's performers' plays of the kept songs
# The measurement's noise (README): what two seeds of one thing differ by, from two pairs, the horn's and the clarinet's.
NOISE = {"colour in time": 0.3, "colour at rest": 0.3, "all": 0.3, "2 starts": 0.05, "1 movement": 0.06}
BAND, THIRD, OVER = 2.0, 0.7, 12.0


def say(line):
    line = f"{time.strftime('%d.%m %H:%M')}  {line}"
    print(line, flush=True)
    with open(LAST / "verdicts.txt", "a") as f:
        f.write(line + "\n")


# ---- lessons


def loud_high(take, notes):
    """A take of the loud notes among the upper half of a player's, one after another: they are few, and came out too dark or too bright."""
    import torch

    hop, a = 220, []
    key = np.array([k for *_, k in notes])
    level = np.array([float(take["level"][int(200 * on) : int(200 * off)].median()) for on, off, _ in notes])
    high = key > np.median(key)
    if high.sum() < 3:
        return None
    for j in np.flatnonzero(high & (level >= np.quantile(level[high], 2 / 3))):
        begin = max(notes[j][0] - 0.1, notes[j - 1][1] if j else 0)
        end = min(notes[j][1] + 0.25, notes[j + 1][0] if j + 1 < len(notes) else 1e9, len(take["level"]) / 200)
        a.append((int(200 * begin), int(200 * end)))
    cut = lambda x, n: torch.cat([x[n * u : n * v] for u, v in a])
    out = take | {"id": take["id"] + "+loud", "sound": cut(take["sound"], hop), **{k: cut(take[k], 1) for k in ("f0", "unlike", "level", "bright")}}
    long = len(out["level"])
    return (out | {"sound": out["sound"][: long * hop]}) if long >= 500 else None


def lessons(kind):
    """What the trials' lessons were, with the brightness over the moving edge, the loud high notes twice, muted notes as a place of their own, and a near relative's music."""
    import torch

    torch.Tensor.cuda = torch.nn.Module.cuda = lambda self, *a, **k: self
    make = torch.tensor
    torch.tensor = lambda *a, **k: make(*a, **{n: v for n, v in k.items() if n != "device"})
    torch.set_num_threads(4)
    sys.path[:0] = [str(HERE.parent / "clarinet"), str(HERE.parent / "instruments")]
    import voice
    from calm import by_curve

    if kind.endswith("-plain"):  # the same without the relative's music
        folder, section, _ = RELATED[kind.removesuffix("-plain")]
        theirs = {r["id"] for r in csv.DictReader(open(ROOT / folder / "split.csv")) if r["section"] == section}
        torch.save([t for t in torch.load(LAST / "net" / f"{kind.removesuffix('-plain')}.pt.0") if t["id"].removesuffix("-watched") not in theirs], LAST / "net" / f"{kind}.pt.0")
        return
    name, every, of = kind, [], SOUND[kind]
    more = [RELATED[kind]] if kind in RELATED else []
    part = LAST / "net" / f"{name}.part{os.getpid()}"
    for folder, section, times in [*of["music"], *more, *((*n, 0) for n in of["notes"])]:
        folder = ROOT / folder
        rows = [r | {"teach": "test" if r["id"] in HELD_OUT else ""} for r in csv.DictReader(open(folder / "split.csv"))]
        with open(f"{part}.csv", "w", newline="") as f:
            table = csv.DictWriter(f, list(rows[0]))
            table.writeheader()
            table.writerows(rows)
        voice.lessons(folder, f"{part}.csv", str(part), section)
        got = [by_curve(t, folder) for t in torch.load(f"{part}.0")]
        learned = [t for t in got if t["part"] == "train"]
        every += got + learned * max(times - 1, 0)
        if not times and "mute" not in str(folder):
            for t in learned:
                notes = [n[:3] for n in json.loads((folder / "scores" / f"{t['id']}.json").read_text())["notes"]]
                every += [x for x in [loud_high(t, notes)] if x is not None]
    first = [t for t in every if t["part"] == "train"][:2]  # the trainer wants something to watch; it decides nothing
    every += [t | {"id": t["id"] + "-watched", "part": "val"} for t in first]
    torch.save(every, f"{part}.all")
    Path(f"{part}.all").replace(LAST / "net" / f"{name}.pt.0")
    for f in (Path(f"{part}.0"), Path(f"{part}.csv")):
        f.unlink()
    long = lambda some: round(sum(len(t["sound"]) for t in some) / 44100 / 60, 1)
    for player in sorted({t["singer"] for t in every}):
        mine = [t for t in every if t["singer"] == player and t["part"] == "train"]
        print(name, player, long(mine), "minutes heard, of them loud and high once more", long([t for t in mine if t["id"].endswith("+loud")]))
    assert not any(t["id"] in HELD_OUT and t["part"] == "train" for t in every)


# ---- today's network and patch


def today(kind, many=8):
    """The kept song by today's network, by as many draws as the new ones, on the processor: LAST/was/KIND/1, ..."""
    import torch

    torch.Tensor.cuda = torch.nn.Module.cuda = lambda self, *a, **k: self
    load = torch.load
    torch.load = lambda *a, **k: load(*a, **{**k, "map_location": "cpu"})
    torch.set_num_threads(4)
    torch.set_grad_enabled(False)
    sys.path[:0] = [str(HERE.parent / "clarinet"), str(HERE.parent / "instruments")]
    import voice
    from calm import by_curve
    from calm import load as calmed

    of = SOUND[kind]
    checkpoint, material = (ROOT / w for w in of["net"].split())
    net, names, _ = calmed(checkpoint)
    for t in torch.load(f"{material}.0"):
        if t["id"] in of["song"].split():
            given = voice.given(by_curve(t, ROOT / of["proof"].split()[1]), names)
            for d in range(1, many + 1):
                (LAST / "was" / f".{kind}" / str(d)).mkdir(parents=True, exist_ok=True)
                np.save(LAST / "was" / f".{kind}" / str(d) / f"{t['id']}.npy", voice.play(net, given, d).numpy())
    (LAST / "was" / f".{kind}").rename(LAST / "was" / kind)  # there only when whole


def tools():
    """The judges, with the patches they lack. Every worker reads this file again."""
    sys.path[:0] = [str(HERE.parent / "brass"), str(HERE.parent / "instruments")]
    import brass

    brass.proof.PATCH |= {"piccolo": "piccolo"}
    brass.takes.REACH |= {"piccolo": (450, 4500)}
    brass.proof.RANGE |= {"piccolo": (450, 4500)}
    return brass


if len(sys.argv) > 1 and (sys.argv[1] == "patched" or __name__ == "__mp_main__"):
    tools()


def patched(kind):
    brass = tools()
    notes = dict((section, folder) for folder, section in SOUND[kind]["notes"] if "mute" not in folder)
    for section, ids in SOUND[kind]["kept"].items():
        folder, own, out = ROOT / notes[section], LAST / "patch" / f"{section}-notes", LAST / "patch" / section
        (own / "scores").mkdir(parents=True, exist_ok=True)
        out.mkdir(exist_ok=True)
        for part in ("curves", "sound"):
            (own / part).exists() or (own / part).symlink_to((folder / part).resolve())
        with open(own / "list.csv", "w") as f:
            f.write("id,instrument,score,slurs,part\n" + "".join(f"{t},{section},,,test\n" for t in ids.split()))
        for t in ids.split():
            (own / "scores" / f"{t}.json").write_text(json.dumps(json.loads((folder / "scores" / f"{t}.json").read_text()) | {"least": 25}))
        sys.argv = ["proof", os.environ["PLAY"], os.environ["PATCHES"], str(own), str(own / "list.csv"), str(own / "proof"), section, "--jobs", "4"]
        brass.proof.main()
        for t in ids.split():
            y = np.zeros(len(np.load(folder / "sound" / f"{t}.npy")), np.float32)
            parts, played = brass.proof.breaths(json.loads((own / "scores" / f"{t}.json").read_text()))
            for k, breath in enumerate(parts):
                wav, at = own / "proof" / f"{t}_{k}.a.wav", max(played[breath[0]][0] - brass.proof.LEAD, 0) * brass.measure.HOP
                if wav.exists():
                    x = brass.measure.read(wav).astype(np.float32)[: len(y) - at]
                    y[at : at + len(x)] = x
            np.save(out / f"{t}.npy", y)


# ---- verdicts


def run(*words):
    """One of our judges, with the reading of its table: {row: {side: number}}, and its text."""
    env = os.environ | {"CUDA_VISIBLE_DEVICES": ""}
    done = subprocess.run([sys.executable, "-W", "ignore", "-I", str(HERE.parent / "brass" / "brass.py"), *map(str, words)], capture_output=True, text=True, env=env)
    if done.returncode:
        raise SystemExit(f"{' '.join(map(str, words))}\n{done.stderr[-1500:]}")
    return done.stdout


def heard(where, kind, ids, **folders):
    """The table of `hear.py`. A folder that holds draws (1/, 2/, ...) stands with their mean, and its worst draw as "NAME worst"."""
    proof, shared, listing = (ROOT / w for w in where.split())
    each = {k: sorted((d for d in Path(v).glob("[0-9]*") if d.is_dir()), key=lambda d: int(d.name)) or [Path(v)] for k, v in folders.items()}
    text = run("hear", proof, shared, listing, kind, *(f"{k}{d}={v}" for k, vs in each.items() for d, v in enumerate(vs, 1)), "--", *ids.split(), "each")
    lines = text.splitlines()
    sides, rows = lines[1].split(), {}
    for line in lines[2:]:
        words = line.split()  # a long name pushes its numbers to the right
        if line.startswith("  "):  # a measure's own part, with one number more
            words = ["part", *words[:-1]]
        if len(words) > len(sides) and all(re.fullmatch(r"-?[\d.]+|nan", w) for w in words[-len(sides):]):
            rows[" ".join(words[: -len(sides)])] = dict(zip(sides, map(float, words[-len(sides):])))
    # The rise jumps by a tenth of a second where a rest lies just 20 dB under its note; how slowly a note comes stands in its place, for every side.
    made = [rows[r] for r in ("2 slowness", "part dip", "part noise at a start") if r in rows]
    rows["2 starts"] = {s: float(np.mean([v for r in made if np.isfinite(v := r[s])] or [np.nan])) for s in sides}
    jumps = re.search(r"recording (\d+), most allowed ([\d.]+); (.*)", text)
    rows["jumps"] = {w.split()[0]: float(w.split()[1]) for w in jumps[3].split(", ")}
    table = {}
    for name, row in rows.items():
        table[name] = {s: v for s, v in row.items() if s in ("a", "b", "b+eq")}
        for k, vs in each.items():
            got = [row[f"{k}{d}"] for d in range(1, len(vs) + 1)]
            table[name] |= {k: max(got) if name == "jumps" else float(np.mean(got)), f"{k} worst": max(got, key=abs)}
    table["jumps"]["most"] = float(jumps[2])
    return table


def thirds(folder, shared, ids):
    """Colour at rest of the kept notes: soft, middle, loud."""
    text = run("kept", ROOT / shared, folder, *ids.split())
    return {k: float(re.search(rf"  {k} .*?at rest ([\d.]+)", text)[1]) for k in ("soft", "middle", "loud")}


def against(table, new, was, rows, allowed=NOISE):
    """What of these rows is worse than today's best, beyond the measurement's noise."""
    out = []
    for name in rows:
        a, b = table[name][new], table[name][was]
        worse = a > b + allowed[name] if name in allowed else abs(a) > abs(b) + BAND
        if worse and np.isfinite(b):
            out.append(f"{name} {a:.2f} (today {b:.2f})" + (parts(table, new, was) if name == "2 starts" else ""))
    return out


def parts(table, new, was):
    """The three measures that make "2 starts"."""
    return " [" + ", ".join(f"{r.split(' ', 1)[1]} {table[r][new]:.2f}/{table[r][was]:.2f}" for r in ("2 slowness", "part dip", "part noise at a start") if r in table) + "]"


def loudest(log):
    found = [float(v) for v in re.findall(r"the loudest frame (-?[\d.]+) dB over", Path(log).read_text())]
    return max(found) if found else np.nan


def judged(name, kind, log, new, plainly=False):
    kind = kind.removesuffix("-plain")
    of, bad, told, rows, today = SOUND[kind], [], [], {}, {}
    was = [LAST / "was" / kind, ROOT / of["was"].split()[1]] if "was" in of else None  # today's network, by as many draws
    songs = ([(kind, of["song"], of["proof"])] if of["song"] else []) + ([of["other"]] if "other" in of else [])
    for section, ids, where in songs:
        table = heard(where, section, ids, **({"was": was[0]} if was else {}), new=new)
        side = "was" if was else "a"
        rows |= {(section, r): abs(table[r]["new"]) for r in table if r in NOISE or r.startswith("noise ") and "mean" not in r}
        today |= {(section, r): abs(table[r][side]) for r in table if r in NOISE or r.startswith("noise ") and "mean" not in r}
        bands = [f"noise {w} {b}" for w in ("held", "change") for b in ("0.2-1.2", "1.2-3", "3-6")]
        bad += [f"{section}: {b}" for b in against(table, "new", side, [*NOISE, *bands])]
        if table["jumps"]["new"] > max(table["jumps"]["most"], table["jumps"].get(side, 0)):
            bad.append(f"{section}: jumps {table['jumps']['new']:g}, allowed {table['jumps']['most']:g}")
        show = lambda r, form=".2f": f"{table[r]['new']:{form}} (worst {table[r]['new worst']:{form}}, today {table[r][side]:{form}})"
        told.append(f"{section} all {show('all')}, starts {show('2 starts')}, movement {show('1 movement')}, noises " + ", ".join(show(b, "+.0f") for b in bands))
    shared = dict((section, folder) for folder, section in of["notes"] if "mute" not in folder)
    for section, ids in of["kept"].items():
        ours, theirs = (thirds(at, shared[section], ids) for at in (new / "1", was[1] if was else LAST / "patch" / section))
        rows |= {(section, k): ours[k] for k in ours}
        today |= {(section, k): theirs[k] for k in theirs}
        bad += [f"{section}'s {k} notes {ours[k]} (today {theirs[k]})" for k in ours if ours[k] > theirs[k] + THIRD]
        told.append(f"{section}'s notes " + ", ".join(f"{k} {ours[k]} ({theirs[k]})" for k in ours))
    if not loudest(log) <= OVER:
        bad.append(f"loudest frame {loudest(log)} dB over the asked")
    say(f"{name}{', without the calming' if plainly else ''}: {'FAILS: ' + '; '.join(bad) if bad else 'passes'} | {' | '.join(told)}")
    return bad, rows, sum(rows[k] > today[k] for k in rows) / len(rows)


def sound(name, kind, log, plain=None):
    """The bar, as we play; then the same without the calming of held notes (`../clarinet/calm.py`), a rule that goes if nothing needs it."""
    bad, rows, worse = judged(name, kind, log, LAST / "d" / name)
    if plain:
        bare, other, bare_worse = judged(name, kind, plain, LAST / "d" / f"{name}-plain", True)
        spread = lambda row: NOISE.get(row, BAND if row.startswith("noise ") else THIRD)
        needs = [f"{s} {r} {other[s, r]:g} for {rows[s, r]:g}" for s, r in rows if other[s, r] > rows[s, r] + spread(r)]
        free = not bare and (bool(bad) or not needs)  # passes without, and with it either fails or is no better
        (LAST / "d" / f"{name}.calm").write_text("0" if free else "150")
        say(f"{name}, the calming: " + ("not needed" if free else "needed: " + "; ".join(needs or ["without it the bar is missed"])))
        bad, rows, worse = ([], other, bare_worse) if free else (bad, rows, worse)
    colours = [v for (_, r), v in rows.items() if r in ("all", "soft", "middle", "loud")]
    (LAST / "d" / f"{name}.score").write_text(json.dumps([worse, float(np.mean(colours))]))
    return bool(bad)


WINDOW = 1024  # samples: of 256 to 4096 the one that told attacks made slower best, on the tuba of the trials and learned music


def missed(folder, proof, ids, window=WINDOW, change=None):
    """How far a network's level lies from the recording's at each start after a rest, dB: from 40 ms before a note to 150 ms after, the mean of its draws.
    FOLDER/1, ... hold the plays. A take's gain is not the start's matter: what a play differs by in the held parts, in the middle, is taken off."""
    sys.path[:0] = [str(HERE.parent / w) for w in ("instruments", "curves", "") if str(HERE.parent / w) not in sys.path]
    import near
    from near import measure

    hertz = np.fft.rfftfreq(window, 1 / measure.RATE)
    level = lambda x: 10 * np.log10((np.abs(np.fft.rfft(measure.frames(x.astype(float), window) * np.hanning(window))) ** 2)[:, (hertz > 30) & (hertz < 12000)].sum(1) + 1e-12)
    out = []
    for take in ids.split():
        notes = [(100 * n[0], 100 * n[1]) for n in json.loads((proof / "scores" / f"{take}.json").read_text())["notes"]]
        real, *ours = (level(x) for x in [np.load(proof / "sound" / f"{take}.npy"), *(y if change is None else change(y, notes) for y in (np.load(folder / str(d) / f"{take}.npy") for d in range(1, len(list(folder.glob("[0-9]"))) + 1)))])
        held = np.concatenate([np.arange(int(on) + 15, int(off) - 3) for on, off in notes])
        held = held[held < min(len(x) for x in (real, *ours))]
        ours = [x - np.median(x[held] - real[held]) for x in ours]
        before = -100
        for on, off in notes:
            if off - on >= 15 and on - before >= 5 and on >= 4:
                at = slice(int(on) - 4, int(on) + 15)
                out.append(np.mean([np.abs(x[at] - real[at]).mean() for x in ours]))
            before = off
    return np.array(out)


def control(with_, without, kind="tuba", most=0.3):
    """Whether the noise's cure costs the starts a network never learned: two networks alike but for it, start by start."""
    of, told = SOUND[kind], {}
    folder = lambda f: ROOT / f.replace("-m", "")
    music, single = folder(of["music"][0][0]), folder(of["notes"][0][0])
    for what, sets in (("not learned", [(music, of["song"]), (single, of["kept"][kind])]), ("learned", [(music, of["rest"])])):
        a, b = (np.concatenate([missed(Path(n), at, ids) for at, ids in sets]) for n in (with_, without))
        d = a - b
        told[what] = (d.mean(), 2 * d.std(ddof=1) / len(d) ** 0.5)
        say(f"control, {what}: {len(d)} starts, the level's miss {a.mean():.2f} dB with the cure, {b.mean():.2f} without; {d.mean():+.2f}, give or take {told[what][1]:.2f}")
    d, wide = told["not learned"]
    table = heard(of["proof"], kind, of["song"], new=Path(with_), was=Path(without))
    say("control, the kept song: " + "; ".join(f"{r.split(' ', 1)[-1]} {table[r]['new']:.2f} with the cure, {table[r]['was']:.2f} without" for r in ("2 starts", "2 slowness", "part dip", "part noise at a start", "1 movement", "all")))
    say("control: " + ("the cure costs the starts it never learned" if d >= most and d > wide else "it is not the cure" if d + wide < most else "undecided"))


def better(kind, *names):
    """Of the seeds that pass, the one with fewer numbers worse than today's; if alike, the nearer by colour. Ends with 1 if every one is worse in more than half: then a person is asked."""
    got = {n: json.loads((LAST / "d" / f"{n}.score").read_text()) for n in names}
    best = min(names, key=lambda n: got[n])
    told = ", ".join(f"{n} worse than today's in {got[n][0]:.0%} of the numbers" for n in names)
    if min(g[0] for g in got.values()) > 0.5:
        say(f"{kind}: ASK. Both seeds pass, and both are worse in more than half: {told}; today's best stays until then")
        return True
    say(f"{kind}: PASSES with both seeds, {best} is used ({told})")
    lessons = best.rsplit("-", 1)[0]
    (LAST / "use" / kind).write_text(f"{LAST}/net/{best}-rest.pt {LAST}/net/{lessons}.pt")


# ---- performers


def played_line(name, kind, files, place, seed=1):
    """A piece's voices by the performer, on the processor: how far each note lies off its key, and how long the steps last (ms)."""
    sys.path[:0] = [str(HERE), str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
    import teach
    import torch
    from judge import frames, open_net, perform

    import phrases

    marks, dynamic = [-13.0, -10.5, -4.8, -1.0, 2.0], [-9.5, -7.0, 0.0, 10.5, 13.0]  # `../brass/group.py`
    place, off, steps = {k: float(v) for k, v in (w.split("=") for w in place.split(","))}, [], []
    for v, file in enumerate(files):
        score = json.loads((ROOT / file).read_text())["notes"]
        line = np.array([n[:3] for n in score]) * [100, 100, 1]
        loud, at = np.interp([n[3] for n in score], marks, dynamic), 0
        for j, notes in enumerate(phrases.breaths(line)):
            own = notes - [notes[0, 0] - 10, notes[0, 0] - 10, 0]
            rows, now = phrases.knows(own, int((own[-1, 1] + 16) // phrases.STEP * phrases.STEP), kind, "normal")
            p = phrases.Phrase("s", "test", "s", 0, own, rows, now, None)
            p.score = teach.asked(p, loud[at : at + len(own)], how=teach.written(own))
            net = open_net(LAST / "perf" / name, p.score.shape[1], "cpu")
            who = sum(s * net.who(torch.tensor([phrases.SINGERS.index(n)])).detach() for n, s in place.items())
            x = frames(perform(net, [p], 10000 * seed + 1000 * v + j, 1.0, "cpu", who)[0])
            at += len(own)
            for a, b, key in own:
                off.append(abs(np.median(x[int(a + 0.35 * (b - a)) : int(a + 0.8 * (b - a)) + 1, 0]) - key))
            for (a, b, k), (c, d, m) in zip(own, own[1:]):
                if c - b < 2 and k != m and min(b - a, d - c) > 15:
                    fine = np.interp(np.arange(0, 24, 0.1), np.arange(24), x[int(c) - 12 : int(c) + 12, 0]) if len(x) >= c + 12 else [k]
                    way = (np.array(fine) - k) / (m - k)
                    there = np.flatnonzero(way > 0.8)
                    if len(there):
                        left = np.flatnonzero(way[: there[0] + 1] < 0.2)
                        steps.append(there[0] - (left[-1] if len(left) else 0))
    return np.array(off), np.array(steps)


def songs_of(family):
    for kind in FAMILY[family]["kinds"]:
        of = SOUND[kind]
        yield kind, kind, of["song"], of["proof"]
        if "other" in of:
            yield (kind, *of["other"])


def performed(name, family):
    """Movement and starts on the kept songs, against today's: rows of `heard`, by instrument."""
    out = {}
    for net, section, ids, where in songs_of(family):
        if (LAST / "d" / f"{name}-{net}").exists():
            was = {"was": ROOT / WAS_PLAYED[section]} if section in WAS_PLAYED else {}
            out[section] = heard(where, section, ids, **was, new=LAST / "d" / f"{name}-{net}"), "was" if was else "a"
    return out


def moved(name):
    """Movement over 24 draws of the curves (`../curves/judge.py`): three draws wander by more than seeds differ. The mean distance, and the vibrato's figures: real, ours."""
    rows = list(csv.reader(open(LAST / "perf" / name / "moves.csv")))
    said = {r[0]: f"{r[0]} {r[5].split(' ')[0]} (real {r[2].split(' ')[0]})" for r in rows if r[0] in ("vibrato rate", "vibrato depth", "level swing")}
    return float(rows[-1][-1]), ", ".join(said.values())


def performer(name, family):
    log, bad, told = LAST / "log" / f"{name}.log", [], []
    movement, swing = moved(name)
    told.append(f"24 draws: movement {movement:.3f}, {swing}")
    text = log.read_text()
    for section, (table, side) in performed(name, family).items():
        bad += [f"{section}: {b}" for b in against(table, "new", side, ["1 movement", "2 starts"], NOISE | {"2 starts": 0.1})]
        if table["jumps"]["new"] > max(table["jumps"]["most"], table["jumps"].get(side, 0)):
            bad.append(f"{section}: jumps {table['jumps']['new']:g}")
        show = lambda r: f"{table[r]['new']:.2f} (worst {table[r]['new worst']:.2f}, today {table[r][side]:.2f})"
        told.append(f"{section} movement {show('1 movement')}, starts {show('2 starts')}")
    for take, furthest in re.findall(r"^(\w+) \d+ notes; off the key.*?the furthest ([\d.]+)", text, re.M):
        if float(furthest) > 1:
            bad.append(f"{take}: a note {furthest} half-tones astray")
    if not loudest(log) <= OVER:
        bad.append(f"loudest frame {loudest(log)} dB over the asked")
    kind, files, place = FAMILY[family]["line"]
    lines = [(kind, files, place)] + ([("bassoon", [f"brass/piece/hr{k}.json" for k in range(1, 9)], "sV=0.5,sI=0.5")] if family == "winds" else [])
    for kind, files, place in lines:
        off, steps = played_line(name, kind, files, place)
        far, step = 100 * (off > 0.3).mean(), float(np.median(steps)) if len(steps) else np.nan
        told.append(f"{kind}'s piece {far:.1f} % over 0.3, the furthest {off.max():.2f}, step {step:.0f} ms")
        if far > 5 or off.max() > 1 or not 12 <= step <= 24:
            bad.append(told[-1])
    for block in re.findall(r"^== told (\w+)\n((?:told .*\n)+)", text, re.M):
        got = {float(a): (float(b) - 3, float(c)) for a, b, c in re.findall(r"told (-?[\d.]+) dB: loud, over the usual at the key (-?[\d.]+) bright (-?[\d.]+)", block[1])}
        loud = [got[k][0] for k in sorted(got)]
        told.append(f"{block[0]} told -7, 0, 10.5: {loud[0]:.1f} {loud[1]:.1f} {loud[2]:.1f} dB, {got[10.5][1] - got[-7.0][1]:.0f} brighter")
        if loud != sorted(loud) or any(abs(v[0] - k) > 4 for k, v in got.items()) or (block[0] in ("horn", "trombone") and got[10.5][1] - got[-7.0][1] < 12):
            bad.append(told[-1])
    (LAST / "perf" / name / "verdict.json").write_text(json.dumps({"passes": not bad, "movement": movement}))
    say(f"{name}: {'FAILS: ' + '; '.join(bad) if bad else 'passes'} | {' | '.join(told)}")
    return bool(bad)


def how(with_, without):
    mean = {}
    for name in (with_, without):
        tables = performed(name, "brass")
        mean[name] = [float(np.mean([t["2 starts"]["new"] for t, _ in tables.values()])), moved(name)[0]]
    (a, b), (c, d) = mean[with_], mean[without]
    stay = a <= c - 0.05 and b <= d + 0.05
    (LAST / "how").write_text("1" if stay else "")
    say(f"how a note is played: {'told from now on' if stay else 'not told'} | starts {a:.3f} told, {c:.3f} not; movement {b:.3f} told, {d:.3f} not")


def choose(family, *names):
    read = lambda n: json.loads(f.read_text()) if (f := LAST / "perf" / n / "verdict.json").exists() else {"passes": False, "movement": np.inf}  # broken off
    got = {n: read(n) for n in names}
    passed = [n for n in names if got[n]["passes"]]
    middle = sorted(names, key=lambda n: got[n]["movement"])[len(names) // 2]
    if len(passed) < 2:
        say(f"{family}'s performer: FAILS, {len(passed)} of {len(names)} pass; today's stays")
    elif middle not in passed:
        say(f"{family}'s performer: FAILS, the middle one by movement, {middle}, is the one that failed; today's stays")
    else:
        say(f"{family}'s performer: {middle} is used, the middle one by movement; {len(passed)} of {len(names)} pass")
        (LAST / "use" / family).write_text(middle)


if __name__ == "__main__":
    word, *rest = sys.argv[1:]
    raise SystemExit(int(bool({"lessons": lessons, "was": today, "patched": patched, "sound": sound, "how": how, "better": better, "control": control, "performer": performer, "choose": choose}[word](*rest))))
