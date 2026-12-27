"""Where a phrase frays: note by note, high and low, bodies and ends.

    fray.py SHARED TAKE FIRST LAST FOLDER NAME [notes]      the files that ear.py wrote, SIDE_NAME.wav
"""

import json
import sys
from pathlib import Path

import numpy as np
from scipy.signal import butter, resample_poly, sosfiltfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import proof  # noqa: E402
import takes  # noqa: E402
from near import measure  # noqa: E402

EDGES = [600, 1200, 2000, 3000, 4500, 6000, 9000, 13000]
HIGH = 76


def wobble(x, low, high, rate=200):
    return sosfiltfilt(butter(2, [low, high], "band", fs=rate, output="sos"), x)


def noise(x, a, b, key):
    """Between the partials over the partials, dB for each band, of the frames a to b (hundredths)."""
    n = 2048 if b - a < 25 else 4096
    f = np.fft.rfftfreq(n, 1 / measure.RATE)
    gap, tone = np.zeros(len(EDGES) - 1), np.zeros(len(EDGES) - 1)
    for t in range(a, b, 1):
        c = t * measure.HOP
        if c < n // 2 or c + n // 2 > len(x):
            continue
        around = key[max(t - 3, 0) : t + 4]
        if not np.isfinite(around).all() or np.ptp(around) > 0.5:
            continue
        hertz = 440 * 2 ** ((key[t] - 69) / 12)
        power = np.abs(np.fft.rfft(x[c - n // 2 : c + n // 2] * np.hanning(n))) ** 2
        turn = (f / hertz) % 1
        skirt = np.minimum(np.maximum(5 * measure.RATE / n, 0.02 * f) / hertz, 0.5)
        off = (turn > skirt) & (turn < 1 - skirt)
        for j, (u, v) in enumerate(zip(EDGES, EDGES[1:])):
            w = (f >= u) & (f < v)
            if (w & off).sum() < 4:
                gap[j] = np.nan
            else:
                gap[j] += power[w & off].mean() * w.sum()
                tone[j] += power[w].sum()
    with np.errstate(all="ignore"):
        whole = np.nansum(tone)
        return 10 * np.log10(gap / tone), 10 * np.log10(gap / whole)


def of(x, notes, instrument="violin"):
    """[per note: key, body noise (own band), body noise (whole), end noise, pitch wobble cents, level wobble dB, worst step of level]."""
    level, _ = measure.level_and_bright(x)
    key, _ = takes.pitch(x, level, instrument)
    fast = 10 * np.log10(np.convolve(x**2, np.ones(441) / 441, "same")[:: measure.RATE // 200] + 1e-9)
    shaken = wobble(np.maximum(fast, fast.max() - 45), 10, 50)
    ok = np.isfinite(key)
    straight = np.interp(np.arange(len(key)), np.flatnonzero(ok), key[ok])
    turned = wobble(straight, 10, 45, 100) * 100
    out = []
    for on, off, k in notes:
        on, off = int(on), int(min(off, len(level) - 1))
        if off - on < 20:
            continue
        body, end = (on + 8, max(off - 15, on + 12)), (off - 15, off)
        out.append((k, noise(x, *body, key), noise(x, *end, key), turned[slice(*body)].std(), shaken[2 * body[0] : 2 * body[1]].std(), turned[slice(*end)].std(), shaken[2 * end[0] : 2 * end[1]].std()))
    return out


def main():
    shared, take, first, last, folder, name = sys.argv[1:7]
    score = json.loads((Path(shared) / "scores" / f"{take}.json").read_text())
    parts, notes = proof.breaths(score)
    part = [j for b in parts[int(first) : int(last) + 1] for j in b]
    begin = max(notes[part[0]][0] - proof.LEAD, 0)
    mine = [[notes[j][0] - begin, notes[j][1] - begin, notes[j][2]] for j in part]
    files = sorted(Path(folder).glob(f"*_{name}.wav"))
    found = {f.name[: -len(name) - 5]: of(resample_poly(measure.read(f).astype(float), 147, 160) if measure.read(f).size > 0 and wavrate(f) == 48000 else measure.read(f).astype(float), mine) for f in files if not f.name.startswith("EXTRA_a") and not f.name.startswith("EXTRA_b")}
    show = lambda v: " ".join(f"{q:4.0f}" for q in v)
    for group, pick in (("high", lambda k: k >= HIGH), ("low", lambda k: k < HIGH)):
        for part_, at in (("bodies", 1), ("ends", 2)):
            print(f"\n{group} notes, {part_}: noise over its band's own tone | over the whole, dB from {EDGES[:-1]} | wobble: pitch cents, loudness dB")
            for side, rows in found.items():
                rows = [r for r in rows if pick(r[0])]
                if rows:
                    print(f"{side:14}" + show(np.nanmedian([r[at][0] for r in rows], 0)) + " | " + show(np.nanmedian([r[at][1] for r in rows], 0)) + f" | {np.median([r[2 * at + 1] for r in rows]):5.1f} {np.median([r[2 * at + 2] for r in rows]):5.2f}  most {max(r[2 * at + 1] for r in rows):5.1f} {max(r[2 * at + 2] for r in rows):5.2f}   ({len(rows)})")
    if "notes" in sys.argv:
        for j, k in enumerate(r[0] for r in found["REAL"]):
            print(f"\nkey {k:.0f}: pitch wobble, loudness wobble (body; end), noise over the whole 3-9 kHz (body; end)")
            for side, rows in found.items():
                r = rows[j]
                print(f"  {side:14}{r[3]:5.1f} {r[4]:5.2f};{r[5]:6.1f} {r[6]:5.2f}   {np.nanmean(r[1][1][3:6]):5.0f}; {np.nanmean(r[2][1][3:6]):5.0f}")
        print([(round(a / 100, 2), round(b / 100, 2), k) for a, b, k in mine])


def wavrate(path):
    from scipy.io import wavfile

    return wavfile.read(path)[0]


if __name__ == "__main__":
    main()
