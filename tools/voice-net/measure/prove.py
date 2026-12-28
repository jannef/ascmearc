"""python prove.py CLEAN...: the proofs of each measure on clean real recordings (dry, with words and held notes); a table a proof.

1. What is planted at three known sizes comes back at its size.  2. People against people: how often a singer lies outside the others.
3. The same sound louder, in other formats, higher, or gliding gives the same.  4. The ear: report.py on files somebody has judged, which are kept elsewhere."""
import io
import json
import pathlib
import sys

import numpy as np
import soundfile
from scipy.ndimage import uniform_filter1d
from scipy.signal import istft, resample_poly, stft

import beside
import breaks
import edges
import hisses
import marked
import noise
import periods
import plant
from report import FEW, outside, spreads, together
from sound import RATE, SOUNDING, band, db, prepared, read

HERE = pathlib.Path(__file__).parent
near = lambda found, at, wide=0.03: min((h for h in found if abs(h["at"] - at) < wide), key=lambda h: abs(h["at"] - at), default=None)
row = lambda name, *cells: print(f"{name:46}", *cells)


def said(got, asked):
    """how many came back, and the middle and the worst of what they are off"""
    got = [np.nan if g is None else g for g in got]
    ok = np.isfinite(got)
    off = np.array(got)[ok] - np.array(asked)[ok]
    return f"{ok.sum()} of {len(got)} back" + (f", off by {np.median(off):+.1f}, at worst {off[np.argmax(abs(off))]:+.1f}" if ok.any() else "")


def spots(sounds, count=4):
    """3 s around the middles of held notes: (Sound, the middle's time in it)."""
    out = []
    for s in sounds:
        found = [n["at"] + n["seconds"] / 2 for n in noise.find(s)]
        for t in [t for t in found if 1.5 < t < len(s.x) / RATE - 1.5][:count]:
            i = int(t * RATE)
            out.append((prepared(s.x[i - RATE * 3 // 2 : i + RATE * 3 // 2], RATE), 1.5))
    return out


def planted(sounds, held):
    print("\n1. PLANTED AND FOUND AGAIN")
    for size in (0, -15, -30):
        got = [near(breaks.find(prepared(plant.click(s.x, t, size), RATE)), t, 0.01) for s, t in held]
        row(f"a click of {size} dB in a held note", said([g and g["size"] for g in got], [size] * len(got)))
        got = [near(breaks.find(prepared(plant.cut(s.x, t, size), RATE)), t, 0.01) for s, t in held]
        row(f"a step of {size} dB in a held note", said([g and g["size"] for g in got], [size] * len(got)))
    for size in (0, -12, -24):
        for low, high, name in ((4000, 6000, "kHz 4-6"), (6000, 9000, "kHz 6-9")):
            got = [near(hisses.find(prepared(plant.hiss(s.x, t, size, low=low, high=high, seed=k), RATE)), t + 0.06, 0.06) for k, (s, t) in enumerate(held)]
            row(f"a hiss of {size} dB in {low / 1000:g} to {high / 1000:g} kHz", said([g and g[name] for g in got], [size] * len(got)))
    for front, back in ((0.01, 3.0), (0.03, 9.0), (0.06, 18.0)):  # its ramp goes 40 dB: from 15 under to 3 under is 0.3 of it
        got = [near(hisses.find(prepared(plant.hiss(s.x, t, -10, 0.16, front, seed=k), RATE)), t + 0.08, 0.08) for k, (s, t) in enumerate(held)]
        row(f"a hiss that comes in {back:g} ms", said([g and g["front"] for g in got], [back] * len(got)))
    for long in (0.08, 0.14, 0.24):
        got = [near(hisses.find(prepared(plant.hiss(s.x, t, -10, long, 0.02, seed=k), RATE)), t + long / 2, long / 2) for k, (s, t) in enumerate(held)]
        row(f"a hiss {1000 * long - 30:g} ms long", said([g and g["long"] for g in got], [1000 * long - 30] * len(got)))
    for shut in (0, 0.02, 0.06):
        got = [near(hisses.find(prepared(plant.hiss(s.x, t, -15, 0.03, 0.001, 2000, 9000, shut=shut, seed=k), RATE)), t + 0.01, 0.025) for k, (s, t) in enumerate(held)]
        kinds = [g["kind"] if g else "none" for g in got]
        deep = [g["closed"] for g in got if g]
        row(f"a burst {1000 * shut:g} ms after the voice stops", {k: kinds.count(k) for k in sorted(set(kinds))}, f"closed {np.median(deep):.0f} dB" if deep else "")
    for size in (25, 15, 5):
        got = []
        for s in sounds:
            clean = {round(n["at"], 1): n for n in noise.find(s)}
            y = s.x.copy()
            for b in noise.BANDS:
                part = band(s.x, *b)
                power = np.convolve(part**2, np.ones(2400) / 2400, "same")
                y += plant.coloured(len(y), *b, 3) * np.sqrt(power) * 10 ** (-size / 20)
            for n in noise.find(prepared(y, RATE)):
                c = clean.get(round(n["at"], 1))
                if c:  # its own noise and the planted one together; what is planted counts as sound too
                    got.append([[n[k], db(1 / (10 ** (-c[k] / 10) + 10 ** (-size / 10)))] for k in noise.NAMES])
        got = np.array(got, float)
        for k, name in enumerate(noise.NAMES):
            row(f"noise {size} dB under a held note, {name}", said(got[:, k, 0], got[:, k, 1]))


def edged(held):
    print("\n1b. HOW FAST AND HOW DEEP: noise that comes or goes by 60 dB, in place of the voice (0 ms: the fastest that can be seen, dB a ms)")
    for ms in (0, 2, 5, 10, 20):
        for way in ("up", "down"):
            best = []
            for seed, (s, t) in enumerate(held):
                n = RATE // 5
                noise_ = plant.coloured(n, 100, 18000, seed) * SOUNDING / 2
                ramp = np.clip((np.arange(n) - n / 2) / max(ms * RATE / 1000, 1), 0, 1)
                gain = 10 ** ((ramp - 1) * 3)
                y = s.x.copy()
                i = int(t * RATE) - n // 2
                y[i : i + n] = noise_ * (gain if way == "up" else gain[::-1])
                e = [o for o in edges.find(prepared(y, RATE))[0] if o["way"] == way and abs(o["at"] - t) < 0.03]
                best.append([max([o["fast"] for o in e if o["band"] == k], default=np.nan) for k in range(5)])
            row(f"{way}, in {ms} ms" + (f": {60 / ms:g} a ms" if ms else ""), " ".join(f"{name} {v:4.1f} ({lo:.0f} to {hi:.0f})" for name, v, lo, hi in zip(edges.NAMES, *np.nanquantile(best, [0.5, 0, 1], 0))))
    for deep in (-20, -40, -60):
        got = []
        for seed, (s, t) in enumerate(held):
            y = s.x.copy()
            i, n = int(t * RATE), RATE // 25
            y[i : i + n] = plant.coloured(n, 100, 18000, seed) * plant.amp(deep + 9.5)
            h = [o for o in edges.find(prepared(y, RATE))[1] if abs(o["at"] - t - 0.02) < 0.025 and o["band"] == 1]
            got.append(min((o["bottom"] for o in h), default=None))
        row(f"a hole of 40 ms, its noise {deep} dB in 1 to 3 kHz", said(got, [deep] * len(got)))


def signed(held):
    print("\n1c. WITH MARKS: hiss, silence, burst, and a band taken down, laid into held notes")
    for shut, burst in ((-60, -10), (-40, -20), (-30, -20)):
        out = []
        for seed, (s, t) in enumerate(held):
            y, marks, at = s.x.copy(), [("a", t - 0.25, t)], int(t * RATE)
            parts = (("s", 0.1, -10), ("", 0.05, shut), ("t", 0.02, burst))
            for k, (sign, long, size) in enumerate(parts):
                n = int(long * RATE)
                y[at : at + n] = plant.coloured(n, 1000, 11000, 3 * seed + k) * plant.amp(size)
                at += n
            y[at : at + RATE // 5] = 0
            marks += [("s", t, t + 0.1), ("t", t + 0.1, t + 0.17)]
            out.append({o["name"]: o["value"] for o in marked.find(prepared(y, RATE), marks)})
        get = lambda name: [o.get(name) for o in out]
        row(f"closure {-10 - shut} dB under the s", said(get("stop after a hiss: closure under the sound before"), [-10 - shut] * len(out)))
        row(f"burst {burst - shut} dB over the closure", said(get("stop after a hiss: burst over the closure"), [burst - shut] * len(out)))
    for size in (-15, -30, -45):
        out = []
        for seed, (s, t) in enumerate(held):
            y, at = s.x.copy(), int(t * RATE)
            y[at : at + RATE // 2] = 0
            y[at + RATE // 10 : at + RATE // 6] = plant.coloured(RATE // 6 - RATE // 10, 1000, 11000, seed) * plant.amp(size)
            out += [o["value"] for o in marked.find(prepared(y[: at + RATE // 2], RATE), [("a", t - 0.25, t)]) if o["name"].startswith("last sound")]
        row(f"noise {size} dB from 100 ms after the last sound", said(out, [size] * len(out)))
    for size in (0, -12, -24):
        out = []
        for s, t in held:
            out += [o["value"] for o in marked.find(prepared(plant.hiss(s.x, t, size, 0.12, 0.005, 2000, 3000), RATE), [("a", t - 0.25, t), ("ʃ", t, t + 0.12)]) if o["name"] == "ʃ: kHz 2-3"]
        row(f"a hiss of {size} dB in 2 to 3 kHz", said(out, [size] * len(out)))
    for size in (-6, -15, -30):
        out = []
        for s, t in held:
            y = s.x - (1 - 10 ** (size / 20)) * plant.only(s.x, 2800, 6400) * np.interp(np.arange(len(s.x)) / RATE, [t - 0.01, t, t + 0.08, t + 0.09], [0, 1, 1, 0])
            marks = [("a", t - 0.2, t), ("l", t, t + 0.08)]
            was, now = ([o["value"] for o in marked.find(prepared(z, RATE), marks) if o["name"] == "l: kHz 3-6 beside its vowel"][0] for z in (s.x, y))
            out.append(now - was)
        row(f"3 to 6 kHz taken down by {-size} dB for 80 ms", said(out, [size] * len(out)))


def pulsing():
    print("\n1d. MADE VOICES: pulses that are unsteady, hiss that beats, and both")
    for name, under in (("people's middle", (35, 18, 14, 7, 3, -3)), ("the hissiest of people", (25, 10, 8, 2, -3, -8)), ("little hiss", (40, 28, 22, 18, 8, 4))):
        for hertz in (130, 260):
            for time, strength, beat in ((0, 0, 0), (0, 0, 0.8), (0.004, 0.04, 0), (0.01, 0.06, 0), (0.004, 0.04, 0.8)):
                found = [o for seed in range(8) for o in periods.find(prepared(plant.voice(hertz, time, strength, beat, under, seed), RATE))]
                middle = lambda name: np.median([o["value"] for o in found if o["name"] == "period: " + name] or [np.nan])
                row(f"{name}, {hertz} Hz, unsteady {100 * time:g} %, beat {beat}", f"time {middle('unsteady time, %'):.2f}; tone over it (planted {under[2:]}) " + " ".join(f"{middle(f'tone over the rest, dB, {n}'):.0f}" for n in periods.NAMES) + "; beat " + " ".join(f"{middle(f'beat of the rest, {n}'):.2f}" for n in periods.NAMES))


def besides(sounds):
    print("\n1e. BESIDE THE RECORDING, 10 s of each: distance dB, movement dB (middle, least to most), and how many keep their distance")
    n = 480

    def smeared(x, ms):
        """its loudness in 1/3 octaves spread over ms, on the same fine sound: a mean of takes that differ in time"""
        f, t, S = stft(x, RATE, nperseg=n, noverlap=n * 3 // 4)
        power = np.abs(S) ** 2
        return istft(S * np.sqrt(uniform_filter1d(power, max(round(ms / 2.5), 1), axis=1) / np.maximum(power, 1e-20)), RATE, nperseg=n, noverlap=n * 3 // 4)[1][: len(x)]

    def noisy(x, size):
        return x + np.random.default_rng(1).standard_normal(len(x)) * np.sqrt(np.convolve(x**2, np.ones(2400) / 2400, "same")) * 10 ** (size / 20)

    ways = {"itself": lambda x: x, "itself, 10 dB softer": lambda x: x * 0.316, "5 ms late": lambda x: np.r_[np.zeros(240), x[:-240]], "20 ms late": lambda x: np.r_[np.zeros(960), x[:-960]]}
    ways |= {f"smeared over {ms} ms": lambda x, ms=ms: smeared(x, ms) for ms in (10, 30, 60, 100)}
    ways |= {f"noise {-d} dB under it": lambda x, d=d: noisy(x, d) for d in (-40, -30, -20, -10)}
    ways |= {f"{d} dB more over 3 kHz": lambda x, d=d: x + (10 ** (d / 20) - 1) * plant.only(x, 3000, 20000) for d in (3, 6, 12)}
    for name, way in ways.items():
        got = [beside.scores([prepared(way(s.x[: 10 * RATE]), RATE)], prepared(s.x[: 10 * RATE], RATE)) for s in sounds]
        d, m, counts = (np.array(g, float) for g in zip(*got))
        row(name, f"distance {np.median(d):.2f} ({d.min():.2f} to {d.max():.2f}), movement {np.median(m):+.1f} ({m.min():+.1f} to {m.max():+.1f}), {int(counts.sum())} of {len(got)} counted")


def through(x, rate, subtype):
    file = io.BytesIO()
    soundfile.write(file, x, rate, subtype=subtype, format="WAV")
    file.seek(0)
    return prepared(*soundfile.read(file, always_2d=True))


def fooled(sounds):
    print("\n3. THE SAME SOUND, OTHERWISE PUT: the greatest change of a figure's middle, and of the counts")
    def figures(s):
        b, h, n, (e, _) = breaks.find(s), hisses.find(s), noise.find(s), edges.find(s)
        middle = lambda rows, k: np.nanmedian([r[k] for r in rows]) if rows else np.nan
        kinds = {k: [x for x in h if x["kind"] == k] for k in ("hiss", "stop")}
        return ([len(b), len(kinds["hiss"]), len(kinds["stop"])], [middle(kinds["hiss"], k) for k in hisses.NAMES[:4]],
                [middle(kinds["hiss"], k) for k in ("front", "long", "tail")], [middle(n, k) for k in noise.NAMES[:4]],
                [edges.fastest(e, len(s.x) / RATE, k, way, 3) for k in range(4) for way in ("up", "down")],
                [np.nanmedian([o["value"] for o in p if o["name"] == f"period: beat of the rest, {k}"] or [np.nan]) for p in [periods.find(s)] for k in periods.NAMES])
    peak = max(np.abs(s.x).max() for s in sounds)
    ways = {
        "20 dB softer": lambda x: prepared(x / peak * 0.1, RATE),
        "16 bits": lambda x: through(x / peak * 0.5, RATE, "PCM_16"),
        "24 bits": lambda x: through(x / peak * 0.5, RATE, "PCM_24"),
        "44.1 kHz, 16 bits": lambda x: through(resample_poly(x, 147, 160) / peak * 0.5, 44100, "PCM_16"),
        "two channels, one softer": lambda x: prepared(np.stack([x * 0.3, x], 1), RATE),
        "2.3 ms later": lambda x: prepared(np.r_[np.zeros(110), x], RATE),
        "a semitone higher": lambda x: prepared(resample_poly(x, 17, 18), RATE),
        "gliding by 50 cents 5 times a second": lambda x: prepared(glide(x), RATE),
    }
    base = [figures(prepared(s.x, RATE)) for s in sounds]
    for name, way in ways.items():
        other = [figures(way(s.x)) for s in sounds]
        counts = np.array([o[0] for o in other]).sum(0)
        worst = [np.nanmax(np.abs(np.nanmedian(np.array([o[k] for o in other]) - np.array([b[k] for b in base]), 0))) for k in (1, 2, 3, 4, 5)]
        row(name, f"breaks, hisses, stops {np.array([b[0] for b in base]).sum(0)} -> {counts}; hiss {worst[0]:.1f} dB, {worst[1]:.0f} ms; noise {worst[2]:.1f} dB; edges {worst[3]:.1f} dB a ms; beat {worst[4]:.2f}")


def glide(x):
    t = np.arange(len(x)) / RATE
    moved = np.arange(len(x)) + RATE * (2 ** (50 / 1200) - 1) / (2 * np.pi * 5) * np.sin(2 * np.pi * 5 * t)
    fine = resample_poly(x, 4, 1)
    return np.interp(np.clip(moved * 4, 0, len(fine) - 1), np.arange(len(fine)), fine)


def people():
    print("\n2. PEOPLE AGAINST PEOPLE: of each singer's figures, the share outside the middle 90 % of the others' (10 % is even)")
    book = json.loads((HERE / "people.json").read_text())
    for kind in ("hiss", "stop", "noise"):
        others = {who: spreads(book, without=who) for who in book["singers"]}
        for name in book["noise" if kind == "noise" else "hiss"]:
            if name in ("key", "seconds", "wander", "level"):
                continue
            shares = []
            for who, s in book["singers"].items():
                if len(s[kind]) >= 8:
                    shares.append(outside(kind, name, s[kind], others[who]))
            shares = [s for s in shares if s is not None]
            row(f"{kind}, {name}", f"{len(shares)} singers: {100 * np.median(shares):.0f} %, the worst {100 * max(shares):.0f} %" if shares else "nobody")
    for name in sorted({n for s in book["singers"].values() for n in s["marked"]}):
        if name.endswith(("let go", "run together")):
            continue
        own = {w: np.array(s["marked"][name], float) for w, s in book["singers"].items() if len(s["marked"].get(name, [])) >= 3}
        if len(own) < FEW:
            row(f"marked, {name}", f"{len(own)} singers: too few, UNPROVED")
            continue
        shares = []
        for who, v in own.items():
            low, _, high = together([u for w, u in own.items() if w != who]) if sum(len(u) for w, u in own.items() if w != who) >= 20 else (-np.inf, 0, np.inf)
            shares.append(np.mean((v < low) | (v > high)))
        row(f"marked, {name}", f"{len(shares)} singers: {100 * np.median(shares):.0f} %, the worst {100 * max(shares):.0f} %")
    for way in ("up", "down"):
        v = np.array([s[way] for s in book["singers"].values() if s["words"]])
        row(f"passed once in 10 s, {way}, dB a ms", " | ".join(f"{n} {a:.0f} {m:.0f} {b:.0f}" for n, a, m, b in zip(edges.NAMES, v.min(0), np.median(v, 0), v.max(0))))
    per = {w: 60 * s["breaks"] / s["seconds"] for w, s in book["singers"].items()}
    row("breaks a minute", " ".join(f"{v:.0f}" for v in sorted(per.values())))


if __name__ == "__main__":
    people()
    sounds = [s for s in map(read, sys.argv[1:]) if s]
    held = spots(sounds)
    print(len(sounds), "recordings,", len(held), "held notes to lay faults into")
    planted(sounds, held)
    edged(held)
    signed(held)
    pulsing()
    besides(sounds)
    fooled(sounds)
