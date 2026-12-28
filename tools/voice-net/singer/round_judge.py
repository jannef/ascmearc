"""Judges the last round's sound networks by the rule written before them (README.md, "The last round").

    round_judge.py sound OUT OLD.pt OLD_SHARED NEW.pt SHARED RECORDINGS [PART]      1, 3, 4, 5, 7, 8: each on the real curves of PART (`test`; a probe: `val`), each with its own brightness
    round_judge.py high  OUT OLD.pt OLD_SHARED NEW.pt SHARED PLAIN.pt PERFORMER SONG.txt      2
    round_judge.py sing  OUT OLD.pt OLD_PLAIN.pt OLD_SHARED NEW.pt NEW_PLAIN.pt SHARED PERFORMER LINES.txt      6: the lines, once
    round_judge.py words OUT WHISPER ENGLISH_LETTERS GERMAN_LETTERS LINES.txt      6: the verdict

Both sing as the game does: the standing noises at their rest, the guard; today's with the rules by pitch (`[reach]`), the new with none. 7 reads the new with `calm` and with `breath` too, each alone, to tell whether they can go.
"""
import csv
import json
import sys
from multiprocessing import get_context
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[1:1] = [str(HERE.parent / "words"), str(HERE.parent / "curves")]

import numpy as np
import soundfile
import torch

RATE = 44100
KEYS = range(79, 85)  # G5 to C6
HIGHEST = "helmwige"
LOW = 69 + 12 * np.log2(350 / 440)  # key: under it the short windows ask for too much noise (README.md)
NONE, ALL = [[0, 0.0], [1, 0.0]], [[0, 1.0], [1, 1.0]]


def told(text, holds):
    print(text, "HOLDS" if holds else "FAILS", flush=True)


def tensor(y):
    return torch.tensor(np.asarray(y), dtype=torch.float32, device="cuda")[None]


def opened(path, new):
    from sing import load

    voice, singers = load(path)
    voice.stray, voice.heat, voice.breath = 0.0, 1.0, 0.0
    if new:
        voice.beyond = None
    return voice, singers


def reader(job):
    """The breath of one file, read along the pitch it was given."""
    import again

    file, curves = job
    c, (x, _) = np.load(curves), soundfile.read(file)
    got = again.air(x, c["key"].astype(float), c["level"].astype(float))[1]
    return float(np.median(got)) if len(got) else np.nan


def windows(job):
    """Held notes of one file: when, the key, and dB of what lies between the partials over them in two bands."""
    import again

    file, curves = job
    scratch, c = again.tool("scratch"), np.load(curves)
    x, key, level = soundfile.read(file, always_2d=True)[0].mean(1), c["key"].astype(float), c["level"].astype(float)
    ok = ~np.isnan(key)
    loud, straight = ok & (level > np.percentile(level[ok], 80) - 15), np.interp(np.arange(len(key)), np.flatnonzero(ok), key[ok])
    y, seconds, _ = scratch.along(x, straight)
    n = 16 * scratch.POINTS
    bins, out = np.arange(n // 2 + 1), {}
    near = bins % 16
    tone, gap = (near <= 2) | (near >= 14), (near >= 4) & (near <= 12)
    for a in range(0, len(y) - n, n // 2):
        i, j = int(100 * seconds[a]), int(100 * seconds[a + n]) + 1
        if not loud[i:j].all() or np.ptp(straight[i:j]) > 1.6:
            continue
        k = np.interp(100 * seconds[a + n // 2], np.arange(len(straight)), straight)
        hertz, power = bins / 16 * 440 * 2 ** ((k - 69) / 12), np.abs(np.fft.rfft(y[a : a + n] * np.hanning(n))) ** 2
        part = lambda low, high, which: power[(hertz >= low) & (hertz < high) & which].sum() + 1e-20
        out[a] = [k] + [10 * np.log10(part(*b, gap) * 16 / 9 / part(*b, tone)) for b in ((1200, 3000), (3000, 6000))]
    return out


def sound(out, old, old_shared, new, shared, recordings, part="test", women=False):
    """With `women`, on theirs alone: beginnings are read on them, and held low notes, which are the men's, on nobody."""
    import clear_judge
    import hybrid
    import rest
    from sing import SAID, on_frames, place

    # A take in which nothing can be read must not end the others.
    rest.NOISE = rest.NOISE.replace("    got = scratch.scratch(path)\n    print(", "    try:\n        got = scratch.scratch(path)\n    except Exception:\n        got = {f'{a}-{b}': [float('nan')] for a, b in scratch.BANDS}\n    print(")
    vowels = dict(zip("aeiou", SAID))
    rows = [r for r in csv.DictReader(open(Path(shared) / "split.csv")) if r["part"] == part and (r["singer"][0] == "f" or not women) and r["vowel"] in vowels and all((Path(s) / "curves" / f"{r['id']}.npz").exists() for s in (shared, old_shared))]
    real = {r["id"]: str(Path(recordings) / r["file"]) for r in rows}
    far, files, leaps, begins = {}, {}, {}, {}
    for name, path, of in (("now", old, old_shared), ("new", new, shared)):
        voice, singers = opened(path, name == "new")
        (out / name).mkdir(parents=True, exist_ok=True)
        course = []
        for n, r in enumerate(rows):
            c = dict(np.load(Path(of) / "curves" / f"{r['id']}.npz"))
            given, who = on_frames(c, (vowels[r["vowel"]], []), len(c["key"]) / 100), place(r["singer"], singers)
            x = torch.tensor(soundfile.read(real[r["id"]], always_2d=True)[0].mean(1), dtype=torch.float32, device="cuda")
            torch.manual_seed(n)
            with torch.no_grad():
                one, two = voice(*given, who, twice=True)
                many = min(len(x), one.shape[1])
                deep = float(np.nanmedian(c["key"])) < LOW
                far.setdefault((name, deep), []).append(float(hybrid.distance(one[:, :many], x[None, :many], two[:, :many], **({"sizes": (2048, 4096)} if deep else {}))))
                turns = [("told0", one)]
                if name == "new" and voice.kind == "free" and voice.wide > 9:
                    torch.manual_seed(n)
                    more = torch.full_like(given[4][..., :1], 6 / 8)
                    turns.append(("told6", voice(*given[:4], torch.cat([given[4], more], -1), who)))
                if name == "new" and voice.kind == "free" and r["singer"][0] == "m":
                    from sing import OURS

                    for rule in ("calm", "breath"):
                        voice.beyond = {"calm": ALL, "breath": NONE, "lift": NONE} | {rule: OURS["reach"][rule]}
                        torch.manual_seed(n)
                        turns.append((rule, voice(*given, who)))
                    voice.beyond = None
            for turn, y in turns:
                files[name, turn, r["id"]] = file = str(out / name / f"{r['id']}.{turn}.wav")
                soundfile.write(file, y[0].cpu().numpy(), RATE, subtype="FLOAT")
            notes = Path(shared) / "scores" / f"{r['id']}.json"
            if r["singer"][0] == "fm"[not women] and notes.exists():
                for on, off, _ in json.loads(notes.read_text())["notes"]:
                    a = max(int((on - 0.02) * RATE), 0)
                    if a + 4410 <= many:
                        begins.setdefault(name, []).append(float(hybrid.distance(one[:, a : a + 4410], x[None, a : a + 4410], two[:, a : a + 4410], sizes=(256, 512))))
            b = clear_judge.bands(one[0].cpu().numpy(), RATE)
            loud = 10 * torch.log10(b.sum(1))
            here = loud > loud.max() - 35
            b = torch.cat([loud[:, None], 10 * torch.log10(b)], 1)
            course.append((b[6:] - b[:-6]).abs()[here[6:] & here[:-6]].cpu())
        leaps[name] = np.quantile(torch.cat(course).numpy(), 0.999, axis=0)
        kind = voice.kind
        del voice
    print(len(rows), f"takes of {part},", kind)
    for deep in (False, True):
        was, now = (np.median(far[n, deep]) for n in ("now", "new"))
        told(f"1. colour, {'low takes, long windows' if deep else 'takes from F4 up'}, the median distance: today {was:.4f} new {now:.4f}, {100 * (now / was - 1):+.1f} %, at most +1:", now <= 1.01 * was)
    over = leaps["new"] - leaps["now"]
    told(f"3. change over 30 ms, the 99.9th hundredth, the whole and seven bands, dB: today {leaps['now'].round(1)} new {leaps['new'].round(1)}, at most 1 more:", over.max() <= 1)
    if kind != "free":
        return
    heard = rest.noise(list(real.values()) + [files[n, "told0", i] for n in ("now", "new") for i in real])
    off = {}
    for n in ("now", "new"):
        gap = np.array([heard[files[n, "told0", i]] - heard[real[i]] for i in real])
        each = np.array([np.nanmedian(gap[[r["singer"][0] == sex for r in rows]], 0) for sex in ("f" if women else "fm")])
        off[n] = np.abs(each).mean()
        print(f"   {n}: noise less the real take's in four bands, women {each[0].round(1)}" + (f" men {each[1].round(1)}" if not women else ""))
    told(f"4. noise, the mean of these: today {off['now']:.2f} new {off['new']:.2f} dB, at most 0.5 more:", off["new"] <= off["now"] + 0.5)
    if not women:
        held_low(rows, real, files, shared)
    was, now = (np.median(begins[n]) for n in ("now", "new"))
    told(f"8. the first 0.1 s of {len(begins['new'])} notes of {'women' if women else 'men'}, short windows: today {was:.4f} new {now:.4f}, {100 * (now / was - 1):+.1f} %, at most +2:", now <= 1.02 * was)
    if ("new", "told6", rows[0]["id"]) not in files:
        return print("5. this voice is told nothing of breath")
    jobs = [(files["new", t, i], Path(shared) / "curves" / f"{i}.npz") for t in ("told0", "told6") for i in real]
    with get_context("spawn").Pool(4) as pool:
        got = np.array(pool.map(reader, jobs, 4)).reshape(2, -1)
    more = got[1] - got[0]
    told(f"5. breath told 6 dB more: {np.nanmedian(more):.1f} dB more (a tenth under {np.nanquantile(more, 0.1):.1f}, a tenth over {np.nanquantile(more, 0.9):.1f}), 3 to 9:", 3 <= np.nanmedian(more) <= 9)


def held_low(rows, real, files, shared):
    men = [r["id"] for r in rows if r["singer"][0] == "m"]
    jobs = [(f, str(Path(shared) / "curves" / f"{i}.npz")) for i in men for f in (real[i], files["now", "told0", i], files["new", "told0", i], files["new", "calm", i], files["new", "breath", i])]
    with get_context("spawn").Pool(4) as pool:
        got = pool.map(windows, jobs, 4)
    rows_ = np.array([a[k][:1] + [q - w for v in each for q, w in zip(v[k][1:], a[k][1:])] for a, *each in zip(*(got[j::5] for j in range(5))) for k in a if all(k in v for v in each)])
    good = True
    for low, high_, name in ((0, 46.5, "to B flat 2 (decides nothing)"), (46.5, 50.5, "B2 to D3"), (50.5, 54.5, "D sharp 3 to F sharp 3"), (54.5, 59.5, "G3 to B3")):
        q = np.median(rows_[(rows_[:, 0] >= low) & (rows_[:, 0] < high_), 1:], 0)
        print(f"   {name}: noise less the real, 1.2 to 3 and 3 to 6 kHz: today {q[:2].round(1)} new {q[2:4].round(1)} dB; new with calm {q[4:6].round(1)}, with breath {q[6:].round(1)}")
        good &= low == 0 or np.abs(q[2:4]).max() <= 2
    told("7. men's held low notes within 2 dB of the real:", good)


def high(out, old, old_shared, new, shared, plain, performer, song):
    """How far the sound lies from the loudness asked, dB: held notes with vibrato, and the high soprano's song by today's performer."""
    from clear_judge import Stage
    from material import curves
    from sing import OURS, place
    import signs
    import words

    def miss(y, f0, level):
        loud = curves(y)[0]
        n = min(len(loud), len(level))
        return (loud[:n] - level[:n]).cpu().numpy(), (69 + 12 * torch.log2(f0[:n] / 440)).cpu().numpy(), level[:n].cpu().numpy()

    worst = {}
    for name, path, of, lift in (("now", old, old_shared, True), ("now, no lift", old, old_shared, False), ("new", new, shared, False)):
        voice, singers = opened(path, not lift)
        who = OURS[HIGHEST]["who"]
        lips, at = words.Singer(plain, of, who, beyond=True), place(who, singers)
        t = np.arange(400) / 200.45
        rows = {}
        for key in KEYS:
            for v in range(5):
                for more in (0, 6):
                    f0 = 440 * 2 ** ((key + 0.5 * np.sin(2 * np.pi * 6 * t) - 69) / 12)
                    level, bright = lips.usual[v]
                    torch.manual_seed(v)
                    with torch.no_grad():
                        y = voice(tensor(f0), tensor(0 * t + level + more), tensor(0 * t + bright), tensor(0 * t + 1), tensor(np.eye(5)[[v] * len(t)]), at)[0]
                    rows.setdefault(key, []).append(miss(y, tensor(f0)[0], tensor(0 * t + level + more)[0])[0][60:-40].mean())
        held = {k: float(np.mean(x)) for k, x in rows.items()}
        stage = Stage(path, plain, performer, of)
        stage.voices, stage.lips[HIGHEST], stage.place[HIGHEST] = [voice], lips, at
        found, kept = [], voice.forward

        def spy(f0, level, *rest_, **more):
            y = kept(f0, level, *rest_, **more)
            found.append(miss(y[0], f0[0], level[0]))
            return y

        voice.forward = spy
        stage.sing(0, HIGHEST, Path(song).read_text(), 1)
        off, key, level = (np.concatenate(x) for x in zip(*found))
        near = level > np.quantile(level, 0.95) - 25
        sung = {k: float(off[near & (np.abs(key - k) < 0.5)].mean()) for k in KEYS if (near & (np.abs(key - k) < 0.5)).sum() > 20}
        show = lambda x: " ".join(f"{k}: {v:+.1f}" for k, v in x.items())
        print(f"   {name}: held {show(held)} | in the song {show(sung)}", flush=True)
        worst[name] = max(abs(v) for v in [*held.values(), *sung.values()])
    told(f"2. high notes, the worst key's miss: new {worst['new']:.1f} dB, at most 2:", worst["new"] <= 2)


def lines(path):
    import clear_judge

    clear_judge.LINES = [[x.strip() for x in line.split("|")] for line in Path(path).read_text().splitlines() if line.strip() and not line.startswith("#")]
    clear_judge.ASKED = []
    return clear_judge


def sing(out, old, old_plain, old_shared, new, new_plain, shared, performer, text):
    judge = lines(text)
    out.mkdir(parents=True, exist_ok=True)
    for name, free, plain, of in (("now", old, old_plain, old_shared), ("new", new, new_plain, shared)):
        stage = judge.Stage(free, plain, performer, of)
        if name == "new":
            stage.voices[0].beyond = None
        for n, (_, _, ipa) in enumerate(judge.LINES):
            for who, key in ((judge.WOMEN[n % 3], 67 if n % 3 < 2 else 60), ("wotan", 50)):
                x = stage.sing(0, who, judge.score(ipa, key), 1)
                soundfile.write(out / f"{n:02}-{who[:2]}-{name}-1.wav", x.astype(np.float32), 48000, subtype="FLOAT")
        del stage
        print(name, "sung", flush=True)


if __name__ == "__main__":
    does, out, *more = sys.argv[1:]
    if does == "words":
        lines(more.pop()).words(Path(out), *more)
    else:
        {"sound": sound, "high": high, "sing": sing}[does](Path(out), *more)
