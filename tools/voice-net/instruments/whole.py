"""A whole piece's bowed strings by the networks.

    whole.py lines DUMP OUT.json VOICE...            each voice's chords parted into lines, the lines into passages at their rests
    whole.py play OUT.json FOLDER VIOLIN-rest.pt VIOLIN.pt LOWER-rest.pt LOWER.pt PERFORMER [VOICE...]
                                                     FOLDER/VOICE.LINE.PLAYER.npy, each as long as the piece and as loud as its score
    whole.py lay OUT.json FOLDER STEMS SECONDS       STEMS/net-vl.wav and so on: all of them, with their doubles, in the voices' seats; 48 kHz, no hall

A second player is another; the rest of a section are doubles (`section.py`).
"""

import json
import sys
import time
from fractions import Fraction
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from section import LEAD, RATE, Players, shadow  # noqa: E402

PARTS = {"Vl": "violin", "Br": "viola", "Vc": "cello", "CB": "bass"}
REST = 0.5  # s: a longer rest parts two passages
MOST = 60  # s: a longer passage is parted at its longest rest, or its longest note's end, near the middle
DOUBLES = 2
FREE, FAR = 2, 12  # dB: how far a note's loudness may lie from the score's, and how far it is brought at most


def number(text):
    return float(Fraction(text))


def many(voice, lines):
    """Players a line: six for a violin voice that is whole, three for a half or a divided one."""
    return 6 if voice in ("Vl1", "Vl2") and lines == 1 else 3


def lined(notes):
    """Chords parted from the top; a note that comes while others are held takes the free line it is nearest to."""
    lines = []
    for on in sorted({n[0] for n in notes}):
        chord = sorted((n for n in notes if n[0] == on), key=lambda n: -n[2])
        free = [i for i, line in enumerate(lines) if line[-1][1] <= on + 0.02]
        while len(free) < len(chord):
            free.append(len(lines))
            lines.append([])
        if len(chord) < len(free):
            # In the order of the lines, the choice of least movement.
            from itertools import combinations

            far = lambda pick: sum(abs(lines[i][-1][2] - n[2]) + 0.1 * i if lines[i] else 6 for i, n in zip(pick, chord))
            free = list(min(combinations(free, len(chord)), key=far))
        for i, n in zip(free, chord):
            if lines[i] and lines[i][-1][1] > on:
                lines[i][-1][1] = on
            lines[i].append(list(n))
    return lines


def parted(line):
    """[[note...]...]: at rests, and in halves while over MOST."""
    out = [[line[0]]]
    for a, b in zip(line, line[1:]):
        if b[0] - a[1] > REST:
            out.append([])
        out[-1].append(b)
    done = []
    while out:
        p = out.pop(0)
        if p[-1][1] - p[0][0] <= MOST or len(p) < 4:
            done.append(p)
            continue
        middle, reach = (p[0][0] + p[-1][1]) / 2, (p[-1][1] - p[0][0]) / 5
        near = [i for i in range(1, len(p)) if abs(p[i][0] - middle) < reach]
        cut = max(near, key=lambda i: (round(p[i][0] - p[i - 1][1], 2), p[i - 1][1] - p[i - 1][0]))
        out[:0] = [p[:cut], p[cut:]]
    return done


def lines(dump, out, *voices):
    tempo, found, lanes, seats = [], {}, {}, {}
    for w in map(str.split, open(dump)):
        if w[:1] == ["tempo"]:
            tempo.append((number(w[1]), number(w[3])))
        elif w[:1] == ["channel"]:
            seats[f"ch{w[1]}"] = (w[2], float(w[w.index("pan") + 1]), float(w[w.index("gain") + 1]))
        elif w[:1] == ["note"]:
            found.setdefault(w[4], []).append([number(w[2]), number(w[3][1:]), float(w[6]), float(w[7])])
        elif w[:1] == ["lane"] and w[2] == "gain":
            lanes.setdefault(w[1], []).append((number(w[3]), number(w[4][2:]), float(w[5]), float(w[7])))

    def seconds(at):
        return sum((min(at, end) - begin) * period for (begin, period), (end, _) in zip(tempo, [*tempo[1:], (1e9, 0)]) if at > begin)

    def lane(channel, at):
        for a, b, v, w in lanes.get(channel, []):
            if a <= at <= b:
                return v + (w - v) * (at - a) / max(b - a, 1e-9)
        return 0.0

    kept = {}
    for channel, (name, pan, gain) in seats.items():
        if name not in voices:
            continue
        notes = sorted([seconds(a), seconds(a + n), key, g + lane(channel, a)] for a, n, key, g in found[channel])
        kept[name] = {"pan": pan, "gain": gain, "top": max(n[3] for n in notes), "lines": [parted(line) for line in lined(notes)]}
        for i, passages in enumerate(kept[name]["lines"]):
            longs = [p[-1][1] - p[0][0] for p in passages]
            print(name, i, sum(map(len, passages)), "notes in", len(passages), "passages of", round(min(longs), 1), "to", round(max(longs), 1), "s")
    Path(out).write_text(json.dumps(kept))


def level(x):
    return 10 * np.log10(np.mean(x**2) + 1e-10)


def loud(x, n=RATE // 10):
    """The dB of a note's upper quarter, by tenths of a second; a brief one's loudest."""
    if len(x) <= n:
        return level(x)
    power = np.concatenate([[0], np.cumsum(x.astype(float) ** 2)])
    return 10 * np.log10(np.quantile((power[n:] - power[:-n])[:: n // 20], 0.75 if len(x) > 3 * n else 1) / n + 1e-10)


def middle(values, weights):
    order = values.argsort()
    return float(values[order][np.searchsorted(weights[order].cumsum(), weights.sum() / 2)])


def misses(y, first, notes):
    return [g - loud(y[int((a - first + LEAD) * RATE) : int((b - first + LEAD + 0.05) * RATE)]) for a, b, _, g in notes]


def play(plan, folder, violin, violins, lower, lowers, performer, *voices):
    plan, folder = json.loads(Path(plan).read_text()), Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    total = max(p[-1][1] for v in plan.values() for line in v["lines"] for p in line) + 2
    band, last, spent, sung = None, None, 0.0, 0.0
    for name in voices or plan:
        v, part = plan[name], PARTS[name[:2]]
        if part != last:
            band, last = Players(*((violin, violins) if part == "violin" else (lower, lowers)), performer, part), part
        for i, passages in enumerate(v["lines"]):
            for k in range(many(name, len(v["lines"]))):
                whole, begun, log, played = np.zeros(int(total * RATE), np.float32), time.time(), [], []
                for j, notes in enumerate(passages):
                    first = notes[0][0]
                    y, x, mine, strays = band.play([[a - first, b - first, key, g] for a, b, key, g in notes], k, 1000 * list(plan).index(name) + 40 * i + j + 1, 0.6, True, True, v["top"])
                    np.savez(folder / f"{name}.{i}.{k}.{j}.npz", x=x, notes=np.array(mine), first=first)
                    played.append([first, y, misses(y, first, notes), [b - a for a, b, *_ in notes]])
                    log.append(strays)
                    sung += len(y) / RATE
                usual = middle(np.concatenate([p[2] for p in played]), np.concatenate([p[3] for p in played]))
                more = []
                for (first, y, miss, _), notes in zip(played, passages):
                    # The network does not always play as loud as it is asked, by single notes: what is over FREE goes, straight from note to note.
                    by, curve = np.zeros(len(notes)), 0
                    for _ in range(3):
                        off = np.array(miss) - usual
                        by = np.clip(by + off - np.clip(off, -FREE, FREE), -FAR, FAR)
                        curve = np.interp(np.arange(len(y)) / RATE, [(a + b) / 2 - first + LEAD for a, b, *_ in notes], by)
                        miss = misses(y * 10 ** (curve / 20), first, notes)
                    more += by.tolist()
                    y = (y * 10 ** ((usual + v["gain"] + curve) / 20)).astype(np.float32)
                    at = int((first - LEAD) * RATE)
                    y, at = (y[-at:], 0) if at < 0 else (y, at)
                    whole[at : at + len(y)] += y[: len(whole) - at]
                spent += time.time() - begun
                np.save(folder / f"{name}.{i}.{k}.npy", whole)
                print(f"{name} line {i} player {k}: {time.time() - begun:.0f} s; usual {usual:.1f} dB, notes by {min(more):.1f} to {max(more):.1f}, {np.mean(np.array(more) != 0):.0%} of them; most astray {max(log):.1f}", flush=True)
    print(f"{spent:.0f} s for {sung:.0f} s of single players")


def lay(plan, folder, out, seconds, wide=0.12):
    from scipy.io import wavfile
    from scipy.signal import resample_poly

    plan, folder, n = json.loads(Path(plan).read_text()), Path(folder), int(float(seconds) * 48000)
    seat = lambda x, pan: x[:, None] * np.array([np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)], np.float32)
    for part in PARTS:
        ours = np.zeros((n, 2), np.float32)
        for name, v in plan.items():
            if name[:2] != part:
                continue
            for i in range(len(v["lines"])):
                players = many(name, len(v["lines"]))
                for k in range(players):
                    x = np.load(folder / f"{name}.{i}.{k}.npy")
                    stereo = seat(x, v["pan"] + wide * (2 * k / (players - 1) - 1))
                    for c in range(DOUBLES):
                        stereo += seat(shadow(x, 900 + 500 * c + 60 * k, 100, 0.3 + 0.1 * c + 0.023 * k), v["pan"] + wide * (((k + 3 * (c + 1)) % 7) / 3 - 1))
                    # The powers of a line's players and doubles add up to the one voice the score means.
                    stereo = resample_poly(stereo, 160, 147, axis=0)[:n] / np.sqrt(players * (1 + DOUBLES))
                    ours[: len(stereo)] += stereo
        wavfile.write(f"{out}/net-{part.lower()}.wav", 48000, ours)
        print(part, round(level(ours), 1), "dB, peak", round(float(np.abs(ours).max()), 2))


if __name__ == "__main__":
    {"lines": lines, "play": play, "lay": lay}[sys.argv[1]](*sys.argv[2:])
