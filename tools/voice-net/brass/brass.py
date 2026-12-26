"""The strings' and reeds' tools (`../instruments`) with the patches and ranges of brass and winds; the tools themselves stay as they are.

    brass.py takes LIST OUT               `takes.py`
    brass.py proof PLAY PATCHES ...       `proof.py`
    brass.py fit ...                      `noise.py`
    brass.py lay PROOF NOISE.json KIND SHARED    sides for `hear`: `b+eq+n`, the noise on the breath's own filter; `b+one`, `b+one+n`, one filter for the instrument, from the other songs' breaths
    brass.py hear ...                     `hear.py`
    brass.py tones KIND FOLDER OUT        single notes (NAME.wav or .aif) as takes; needs ../singer's Python
    brass.py loud PROOF SHARED            `proof`'s b of single notes through one filter a collection, by loudness and height
    brass.py kept SHARED FOLDER ID...     a network's single notes (`../clarinet/calm.py play`) against the real ones, by brightness (soft, middle, loud) and height
    brass.py what SHARED ID...            colour by loudness, starts, and steps of the real takes
"""

import csv
import json
import multiprocessing
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
import noise  # noqa: E402
import proof  # noqa: E402
import takes  # noqa: E402
from near import measure  # noqa: E402

# Hz: the pitch looked for; the noise between partials looked at
REACH = {"horn": (55, 800), "trumpet": (140, 1300), "flugelhorn": (140, 1000), "trombone": (40, 800), "baritone": (55, 600), "tuba": (27, 400),
         "flute": (240, 2600), "oboe": (220, 1800), "english_horn": (150, 1200), "bassoon": (54, 700)}
# These run in every worker too, since a worker reads this file again.
takes.REACH |= REACH
proof.RANGE |= {k: (max(a, 60), b) for k, (a, b) in REACH.items()}
proof.PATCH |= {"horn": "horn", "trumpet": "trumpet", "trombone": "trombone", "tuba": "tuba", "flute": "flute", "oboe": "oboe", "english_horn": "cor_anglais", "bassoon": "bassoon"}
LOW = {"trombone", "tuba", "bassoon"}
HEIGHTS = {"horn": [55, 59, 63, 67, 71], "flute": [67, 73, 79, 85, 91], "oboe": [61, 67, 73, 79, 85], "english_horn": [54, 60, 66, 72, 78]}
for kind in HEIGHTS.keys() & set(sys.argv):
    noise.HEIGHTS = HEIGHTS[kind]


gaps = noise.held


def held(*args):
    """`noise.held`; a band high above a low note, where its partials leave no gap to look into, is taken as 6 dB under the one below."""
    out = gaps(*args)
    for j in range(3, out.shape[1]):
        empty = ~np.isfinite(out[:, j])
        out[empty, j] = out[empty, j - 1] - 6
    return out


noise.held = held


def sound(row):
    """`takes.sound`, whose rumble filter at 90 Hz would take a horn's lowest notes."""
    from math import gcd

    from scipy.io import wavfile
    from scipy.signal import butter, resample_poly, sosfiltfilt

    rate, x = wavfile.read(row["file"])
    x = x.astype(np.float64) / (1.0 if x.dtype.kind == "f" else float(np.iinfo(x.dtype).max))
    x = x[:, int(row["channel"] or 0)] if x.ndim > 1 else x
    if rate != measure.RATE:
        g = gcd(rate, measure.RATE)
        x = resample_poly(x, measure.RATE // g, rate // g)
    return sosfiltfilt(butter(4, 25 if row["instrument"] in LOW else 45, "high", fs=measure.RATE, output="sos"), x)


takes.sound = sound


def make(listing, out):
    out = Path(out)
    for name in ("curves", "scores", "sound"):
        (out / name).mkdir(parents=True, exist_ok=True)
    rows = list(csv.DictReader(open(listing)))
    with multiprocessing.get_context("spawn").Pool(6) as pool, open(out / "split.csv", "w", newline="") as f:
        table = csv.writer(f, lineterminator="\n")
        table.writerow(["id", "singer", "section", "group", "manner", "part"])
        for row, count, seconds in pool.imap(takes.one, [(r, out) for r in rows]):
            score = out / "scores" / f"{row['id']}.json"
            told = json.loads(score.read_text()) if count else {"notes": [[0, 0, 0]], "tuning": 0}
            print(f"{row['id']:10}{row['player']:4}{row['part']:6}{count:4} of {len(takes.written(row['notes'])):3} notes {seconds:6.1f} s  keys {min(n[2] for n in told['notes'])} to {max(n[2] for n in told['notes'])}  tuning {told['tuning']}")
            if count:
                table.writerow([row["id"], row["player"], row["instrument"], row["piece"], row["manner"], row["part"]])


POINTS = np.geomspace(60, 14000, 33)


def lacks(ours, real, notes):
    """dB by third octaves that a sound of ours lacks of the recording's mean spectrum, their middle taken off (`proof.equal`)."""
    n = 4096
    on = np.concatenate([np.arange(int(a), int(b)) for a, b, _ in notes])
    of = lambda x: (np.abs(np.fft.rfft(measure.frames(x, n)[np.minimum(on, len(x) // measure.HOP - 1)] * np.hanning(n))) ** 2).mean(0)
    f = np.fft.rfftfreq(n, 1 / measure.RATE)
    a, b = of(ours), of(real)
    db = np.array([10 * np.log10((b[w].sum() + 1e-12) / (a[w].sum() + 1e-12)) for p in POINTS for w in [(f > p * 0.87) & (f < p * 1.15)]])
    return np.clip(db - np.median(db), -30, 30)


def through(x, db):
    from scipy.signal import fftconvolve, firwin2

    f = np.linspace(0, 1, 2049)
    gain = 10 ** (np.interp(np.log(np.maximum(f * measure.RATE / 2, 1)), np.log(POINTS), db) / 20)
    return fftconvolve(x, firwin2(4097, f, gain), "same")


def lay(out, table, kind, shared):
    out, shared = Path(out), Path(shared)
    bands, slope = noise.of(table, kind)
    print("noise", np.round(bands, 1).tolist(), f"slope {slope:.2f}")
    each, learned = [], {r["id"] for r in csv.DictReader(open(shared / "split.csv")) if r["part"] == "train"}
    for d in json.loads((out / "result.json").read_text()):
        take, k = d["id"].split("#")
        parts, notes = proof.breaths(json.loads((shared / "scores" / f"{take}.json").read_text()))
        part = parts[int(k)]
        first = max(notes[part[0]][0] - proof.LEAD, 0)
        mine = [[a - first, b - first, key] for a, b, key in (notes[j] for j in part)]
        read = lambda side: measure.read(out / f"{take}_{k}.{side}.wav").astype(float)
        each.append((take, k, mine, read, lacks(read("b"), read("real"), mine)))
    print("one filter, dB:", dict(zip(POINTS.round().astype(int).tolist(), np.median([e[4] for e in each], 0).round(1).tolist())))
    for take, k, mine, read, _ in each:
        one = through(read("b"), np.median([e[4] for e in each if e[0] in learned and e[0][:-1] != take[:-1]], 0))
        for side, x in (("b+eq+n", noise.lay(read("b+eq"), mine, bands, slope, int(k) + 1)), ("b+one", one), ("b+one+n", noise.lay(one, mine, bands, slope, int(k) + 1))):
            proof.write(out / f"{take}_{k}.{side}.wav", x)


def tone(job):
    """One file: its note, if it is one clear note."""
    from math import gcd

    import soundfile
    from scipy.signal import butter, resample_poly, sosfiltfilt

    path, kind, out = job
    x, rate = soundfile.read(path, always_2d=True)
    x = x.mean(1)
    if rate != measure.RATE:
        g = gcd(rate, measure.RATE)
        x = resample_poly(x, measure.RATE // g, rate // g)
    x = sosfiltfilt(butter(4, 25 if kind in LOW else 35, "high", fs=measure.RATE, output="sos"), x)
    level, _ = measure.level_and_bright(x)
    loud = np.flatnonzero(level > np.percentile(level, 95) - 35)
    x = np.pad(x, (20 * measure.HOP, 40 * measure.HOP))[loud[0] * measure.HOP : (loud[-1] + 60) * measure.HOP]
    level, bright = measure.level_and_bright(x)
    key, harm = takes.pitch(x, level, kind)
    voiced = ~np.isnan(key) & (level > np.percentile(level, 95) - 30)
    if voiced.sum() < 40 or np.median(harm[voiced]) < 0.8:
        return None
    note = float(np.median(key[voiced]))
    on = np.flatnonzero(voiced & (np.abs(key - note) < 0.7))
    if len(on) < 40 or len(on) < 0.8 * voiced.sum():
        return None
    key[np.abs(key - note) > 2] = np.nan
    take = path.stem.replace(".", "_").replace("#", "s").replace("_stereo", "")
    np.save(out / "sound" / f"{take}.npy", x.astype(np.float32))
    np.savez_compressed(out / "curves" / f"{take}.npz", key=key.astype(np.float32), level=level.astype(np.float32), bright=bright.astype(np.float32),
                        voiced=voiced.astype(np.float32), harm=harm.astype(np.float32))
    score = {"id": take, "tuning": round(note - round(note), 3), "notes": [[on[0] / 100, on[-1] / 100, round(note)]], "least": 60}
    (out / "scores" / f"{take}.json").write_text(json.dumps(score))
    return take, len(on) / 100, round(note), float(np.median(level[on]))


def tones(kind, folder, out):
    out = Path(out)
    for name in ("curves", "scores", "sound"):
        (out / name).mkdir(parents=True, exist_ok=True)
    files = sorted(p for p in Path(folder).iterdir() if p.suffix in (".wav", ".aif", ".aiff"))
    with multiprocessing.get_context("spawn").Pool(6) as pool:
        got = [g for g in pool.map(tone, [(p, kind, out) for p in files], 4) if g]
    with open(out / "list.csv", "w", newline="") as f:
        table = csv.writer(f, lineterminator="\n")
        table.writerow(["id", "instrument", "score", "slurs", "seconds", "key", "level"])
        for take, seconds, key, level in got:
            table.writerow([take, kind, "", "", seconds, key, round(level, 1)])
    print(len(files), "files,", len(got), "notes, keys", min(g[2] for g in got), "to", max(g[2] for g in got), ", minutes", round(sum(g[1] for g in got) / 60, 1))


def group(take):
    """A single note's collection and its loudness there: `Horn_ff_C2`, `F_Horn_sus_MOHorn_sus_A2_v1_1`."""
    import re

    if found := re.match(r"[A-Za-z]+_(?:vib_|novib_)?(pp|mf|ff)_", take):
        return "one", {"pp": 0, "mf": 1, "ff": 2}[found[1]]
    return "two", int(re.search(r"_v(\d)", take)[1])


def loud(out, shared):
    import near

    out, shared, each = Path(out), Path(shared), []
    for d in json.loads((out / "result.json").read_text()):
        take, k = d["id"].split("#")
        parts, notes = proof.breaths(json.loads((shared / "scores" / f"{take}.json").read_text()))
        first = max(notes[parts[int(k)][0]][0] - proof.LEAD, 0)
        mine = [[a - first, b - first, key] for a, b, key in (notes[j] for j in parts[int(k)])]
        ours, real = (measure.read(out / f"{take}_{k}.{side}.wav").astype(float) for side in ("b", "real"))
        where, how = group(take)
        each.append((where, how, mine[0][2], ours, real, mine, lacks(ours, real, mine)))
    for where in ("one", "two"):
        mine = [e for e in each if e[0] == where]
        if not mine:
            continue
        db = np.median([e[6] for e in mine], 0)
        print(where, len(mine), "notes; the filter", dict(zip(POINTS[::3].round().astype(int).tolist(), db[::3].round(1).tolist())))
        far = [(e[1], e[2], near.colour(through(e[3], db), e[4], e[5]), e[6] - db) for e in mine]
        middle = np.quantile([f[1] for f in far], [1 / 3, 2 / 3])
        for how in sorted({f[0] for f in far}):
            for name, ok in (("low", lambda k: k <= middle[0]), ("middle", lambda k: middle[0] < k <= middle[1]), ("high", lambda k: k > middle[1])):
                f = [x for x in far if x[0] == how and ok(x[1])]
                if f:
                    print(f"  loudness {how} {name:7}{len(f):4} keys {min(x[1] for x in f)}-{max(x[1] for x in f)}  at rest {np.median([x[2]['colour at rest'] for x in f]):5.1f}  in time {np.median([x[2]['colour in time'] for x in f]):5.1f}   lacks, dB:",
                          np.median([x[3] for x in f], 0)[::3].round(0).astype(int).tolist())


def kept(shared, folder, *ids):
    import near

    shared, each = Path(shared), []
    for take in ids:
        notes = json.loads((shared / "scores" / f"{take}.json").read_text())["notes"]
        real, ours = (np.load(Path(at) / f"{take}.npy").astype(float) for at in (shared / "sound", folder))
        bright = np.load(shared / "curves" / f"{take}.npz")["bright"]
        mine = []
        for a, b, key in notes:
            if b - a > 0.3:
                far = near.colour(ours, real, [[100 * a, 100 * b, key]])
                mine.append([float(np.median(bright[int(100 * a) : int(100 * b)])), key, far["colour at rest"], far["colour in time"], far["all"]])
        mine = np.array(mine)
        mine[:, 0] = mine[:, 0].argsort().argsort() * 3 // len(mine)  # this player's softest third, middle, loudest
        each.append(mine)
    v = np.concatenate(each)
    told = lambda name, w: print(f"  {name:8}{w.sum():4} notes  at rest {np.median(v[w, 2]):.2f}, nine tenths {np.quantile(v[w, 2], 0.9):.1f}; in time {np.median(v[w, 3]):.2f}; all {np.median(v[w, 4]):.2f}")
    for k, name in enumerate(("soft", "middle", "loud")):
        told(name, v[:, 0] == k)
    for name, low, high in (("low", 0, 50), ("mid", 50, 62), ("high", 62, 99)):
        if (here := (v[:, 1] >= low) & (v[:, 1] < high)).any():
            told(name, here)
    told("every", v[:, 0] >= 0)


def what(shared, *ids):
    """How the colour goes with loudness, how a note begins, how one steps to the next."""
    shared, held, steps, rise, spit = Path(shared), [], [], [], []
    for take in ids:
        score = json.loads((shared / "scores" / f"{take}.json").read_text())
        c = {k: v.astype(float) for k, v in np.load(shared / "curves" / f"{take}.npz").items()}
        notes = score["notes"]
        x = np.load(shared / "sound" / f"{take}.npy").astype(float)
        from near import starts

        s = starts(x, [[100 * a, 100 * b, k] for a, b, k in notes])
        rise += s["rise"]
        spit += s["noise at a start"]
        for a, b, k in notes:
            u = slice(int(100 * a + 35 * (b - a)), int(100 * a + 80 * (b - a)))
            if b - a > 0.25 and np.isfinite(c["key"][u]).mean() > 0.8:
                held.append((k, np.median(c["level"][u]), np.median(c["bright"][u]), np.nanstd(c["key"][u]), np.nanmedian(c["key"][u]) - score["tuning"] - k))
        for (a, b, k), (p, q, m) in zip(notes, notes[1:]):
            if p - b < 0.02 and k != m and min(b - a, q - p) > 0.15:
                y = c["key"][int(100 * p) - 12 : int(100 * p) + 12]
                ok = np.isfinite(y)
                if ok.sum() < 18:
                    continue
                fine = np.interp(np.arange(0, 24, 0.1), np.flatnonzero(ok), y[ok])
                way = (fine - score["tuning"] - k) / (m - k)
                there = np.flatnonzero(way > 0.8)
                if len(there):
                    left = np.flatnonzero(way[: there[0] + 1] < 0.2)
                    steps.append((abs(m - k), there[0] - (left[-1] if len(left) else 0)))
    h = np.array(held)
    design = np.column_stack([np.ones(len(h)), h[:, 1] - np.median(h[:, 1]), h[:, 0] - 60])
    fit = np.linalg.lstsq(design, h[:, 2], rcond=None)[0]
    print(f"{len(ids)} takes, {len(h)} held notes; loudness {np.percentile(h[:, 1], [5, 50, 95]).round(1)} dB, brightness {fit[1]:+.2f} dB a dB louder, {fit[2]:+.2f} a half-tone higher")
    print("off the written key, half-tones: spread", h[:, 4].std().round(3), "; wavering inside a note, middle and nine tenths", np.quantile(h[:, 3], [0.5, 0.9]).round(3))
    s = np.array(steps)
    print("steps, ms, 25 50 75 90 %:", np.percentile(s[:, 1], [25, 50, 75, 90]).round(0), len(s), "; of a fifth and more", np.median(s[s[:, 0] >= 7, 1]) if (s[:, 0] >= 7).any() else "none")
    print("rise of a breath's first note, ms:", np.percentile(rise, [10, 50, 90]).round(0), "; noise over 5 kHz at a start against its middle, dB:", np.percentile(spit, [10, 50, 90]).round(1))


if __name__ == "__main__":
    word = sys.argv.pop(1)
    if word == "takes":
        make(*sys.argv[1:])
    elif word == "what":
        what(*sys.argv[1:])
    elif word == "proof":
        proof.main()
    elif word == "hear":
        import hear

        hear.main()
    elif word == "fit":
        noise.fit(Path(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5:])
    elif word in ("tones", "loud", "kept"):
        globals()[word](*sys.argv[1:])
    elif word == "lay":
        lay(*sys.argv[1:])
