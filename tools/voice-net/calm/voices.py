"""Does the clarinet's calm (../clarinet/calm.py) do the singers' and the violin's network good? README.md has the criteria.

    voices.py pick SHARED OUT                       OUT/choose.txt and OUT/judge.txt: learned takes, no singer's two sets the same phrase
    voices.py sing CHECKPOINT SHARED OUT IDS [WAY...]     OUT/<way>/<id>.npy, the takes by their measured curves; ../singer's Python, a graphics card
    voices.py bow CHECKPOINT MATERIAL SHARED OUT IDS [WAY...]     the violin's takes, their pitch as ../instruments/takes.py read it
    voices.py tell SHARED ROOT OUT IDS              beside the recordings under ROOT: movement, colour, the vibrato's colour, starts, noise, flicker
"""

import csv
import json
import multiprocessing
import os
import sys
from pathlib import Path

for name in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS"):
    os.environ.setdefault(name, "1")

import numpy as np

HERE = Path(__file__).resolve().parent


def reach(*folders):
    """The neighbours' modules, the first folder first: `measure` is one thing in ../singer and another in ../curves."""
    sys.path[:0] = [str(HERE.parent / x) for x in folders]


def pick(shared, out):
    rows = [r for r in csv.DictReader(open(shared / "split.csv")) if r["part"] == "train" and (shared / "scores" / f"{r['id']}.json").exists()]
    out.mkdir(parents=True, exist_ok=True)
    singers = sorted({r["singer"] for r in rows})
    for name, section, turn in (("choose", "scales", 0), ("judge", "arpeggios", 2)):
        ids = []
        for k, who in enumerate(singers):
            for j, manner in enumerate(("vibrato", "vibrato", "straight", "slow_forte")):
                own = sorted(r["id"] for r in rows if (r["singer"], r["section"], r["manner"]) == (who, section, manner) and r["id"] not in ids)
                ids += own[(k + turn + 2 * j) % len(own) :][:1] if own else []
        (out / f"{name}.txt").write_text("\n".join(ids) + "\n")
        print(name, len(ids), "takes of", len(singers), "singers")


def ways(voice):
    """What may turn the filters: name -> `net.filters` in its place."""
    import torch
    from calm import calm, goes

    net, moving = voice.net, voice.chance - voice.still
    plain, trunk = type(net).filters, net.trunk
    still = lambda c: torch.cat([c[..., :-moving], 0 * c[..., -moving:]], -1)

    def by(answer):
        """The filters with the trunk's answers from `answer`."""

        def filters(c, f0, level, who):
            del net.trunk
            object.__setattr__(net, "trunk", answer)
            try:
                return plain(net, c, f0, level, who)
            finally:
                object.__delattr__(net, "trunk")
                net.trunk = trunk

        return filters

    def mixed(quiet, phase=False):
        """The breath as ever; the tone, or its phases alone, from the quiet answers."""

        def filters(c, f0, level, who):
            tone, air, puffs = plain(net, c, f0, level, who)
            calmed = quiet(c, f0, level, who)[0]
            return (torch.polar(tone.abs(), calmed.angle()) if phase else calmed), air, puffs

        return filters

    def smooth(x, ms):
        n = round(ms / 5)
        bell = torch.hann_window(2 * n + 1, periodic=False, device=x.device)
        y = torch.nn.functional.pad(x.transpose(1, 2), (n, n), mode="replicate").transpose(0, 1)
        return torch.nn.functional.conv1d(y, (bell / bell.sum())[None, None]).transpose(0, 1).transpose(1, 2)

    def rests(c, who):
        """No chance, and where the clarinet's rule says that nothing moves, 150 ms too."""
        x = trunk(still(c), who)
        share = goes(12 * c[..., 0], 20 * c[..., 1])[..., None]
        return x * share + smooth(x, 150) * (1 - share)

    quiet = by(lambda c, who: trunk(still(c), who))
    return {
        "as_it_is": None,
        "clarinet": calm(net, "tone", -150),
        "tone_50": calm(net, "tone", 50),
        "quiet_tone": mixed(quiet),
        "quiet_phase": mixed(quiet, True),
        "quiet_and_rests": mixed(by(rests)),
        "quiet_phase_rests": mixed(by(rests), True),
    }


def sing(checkpoint, shared, out, ids, only):
    reach("singer", "clarinet")
    import torch
    from sing import load, on_frames, place

    torch.cuda.set_per_process_memory_fraction(0.2)
    voice, singers = load(checkpoint)
    voice.stray = 0.0
    all_ = ways(voice)
    # Not cures, but where the tremble comes from: the asked pitch's quick part, and the breath.
    for name in ("pitch_50", "no_breath"):
        all_[name] = None
    for take in ids:
        curves = dict(np.load(shared / "curves" / f"{take}.npz"))
        score = json.loads((shared / "scores" / f"{take}.json").read_text())
        given = on_frames(curves, (score["vowel"], []), len(curves["key"]) / 100)
        for name in only or all_:
            now = list(given)
            if name == "pitch_50":
                log = torch.log(now[0])[None]
                bell = torch.hann_window(21, periodic=False, device="cuda")
                now[0] = torch.exp(torch.nn.functional.conv1d(torch.nn.functional.pad(log, (10, 10), mode="replicate"), (bell / bell.sum())[None, None])[0])
            voice.breath = -100.0 if name == "no_breath" else 0.0
            voice.net.__dict__.pop("filters", None)
            if all_[name]:
                voice.net.filters = all_[name]
            torch.manual_seed(1)
            with torch.no_grad():
                y = voice(*now, place(score["singer"], singers))[0].cpu().numpy()
            (out / name).mkdir(parents=True, exist_ok=True)
            np.save(out / name / f"{take}.npy", y.astype(np.float32))
    print(len(ids), "takes sung")


def bow(checkpoint, material, shared, out, ids, only):
    reach("instruments", "clarinet")
    import torch
    import voice as v
    from calm import by_curve

    torch.cuda.set_per_process_memory_fraction(0.2)
    voice, singers, _ = v.load(checkpoint)
    all_ = ways(voice) | {"no_breath": None, "own_reading": None}
    for take in (t for t in torch.load(f"{material}.0") if t["id"] in ids):
        for name in only or all_:
            voice.breath = -100.0 if name == "no_breath" else 0.0
            voice.net.__dict__.pop("filters", None)
            if all_[name]:
                voice.net.filters = all_[name]
            # `own_reading`: the pitch by the partials' phases, as the violin was judged until now.
            y = v.play(voice, v.given(take if name == "own_reading" else by_curve(take, shared), singers), 1).cpu().numpy()
            (out / name).mkdir(parents=True, exist_ok=True)
            np.save(out / name / f"{take['id']}.npy", y.astype(np.float32))
        print(take["id"], "played", flush=True)


def swing(x, key, notes, near, moves):
    """What each band does with the vibrato, dB at the pitch's top (and, turned a quarter, on the way): one row a held note with one, the note's loudness taken out."""
    from scipy.signal import hilbert

    b = near.bands(x)
    b = np.maximum(b, np.percentile(b.max(1), 90) - 50)
    b = b - 10 * np.log10((10 ** (b / 10)).sum(1, keepdims=True))
    out = []
    for on, off, _ in notes:
        lo, hi = int(on) + 15, min(int(off) - 8, len(key), len(b))
        if off - on < moves.HELD or hi - lo < 45:
            continue
        found = moves.vibrato(key[lo:hi])
        if not found or found[1] < 30:
            out.append(None)
            continue
        part = lambda y: (moves.mean(y, 3) - moves.mean(y, 25))[8:-8]
        h = hilbert(part(key[lo:hi]))
        h /= np.sqrt((np.abs(h) ** 2).mean())
        out.append(np.array([(part(y) * h.conj()).mean() for y in b[lo:hi].T]))
    return out


def flicker(x, near, notes):
    """How far 40 bands go in 40 ms within notes, dB: the life that a calm might take."""
    b = near.bands(x)
    b = np.maximum(b, np.percentile(b.max(1), 90) - 40)
    held = [b[int(on) + 15 : int(off) - 8] for on, off, _ in notes if off - on > 50]
    return [float(np.sqrt(((y[4:] - y[:-4]) ** 2).mean())) for y in held if len(y) > 10]


def one(job):
    reach("curves", "instruments", ".")
    import measure
    import moves
    import near
    from phrases import fill
    from scipy.io import wavfile

    shared, root, out, take, names = job
    score = json.loads((shared / "scores" / f"{take}.json").read_text())
    if bowed := (shared / "sound" / f"{take}.npy").exists():
        import proof
        import takes

        parts, notes = proof.breaths(score)
        parts = [[notes[j] for j in p] for p in parts]
        real = np.load(shared / "sound" / f"{take}.npy").astype(float)
    else:
        notes = [[100 * a, 100 * b, k] for a, b, k in score["notes"]]
        parts = [notes]
        row = next(r for r in csv.DictReader(open(shared / "split.csv")) if r["id"] == take)
        real = measure.read(root / row["file"]).astype(float)
    got = {}
    for name in ("recording", *names):
        x = real if name == "recording" else np.load(out / name / f"{take}.npy").astype(float)
        if bowed:
            level, bright = measure.level_and_bright(x)
            key = takes.pitch(x, level, "violin")[0][: len(level)]
            curves = {"key": key, "level": level[: len(key)], "bright": bright[: len(key)]}
        else:
            curves = measure.measure(x, score["singer"])
        key = np.asarray(curves["key"], float)
        key = fill(key, np.isfinite(key)) - score["tuning"]
        body = np.stack([key, curves["level"], curves["bright"]], 1)
        got[name] = {"moves": moves.gather([moves.of(p, body) for p in parts]), "swing": swing(x, key, notes, near, moves), "starts": near.starts(x, notes), "flicker": flicker(x, near, notes)}
        if name == "recording":
            asked = key
        off = 100 * (key[: len(asked)] - asked[: len(key)])
        got[name]["added"] = [float((y - moves.mean(y, 5))[2:-2].std()) for y in (off[int(a) + 15 : int(b) - 8] for a, b, _ in notes if b - a > 70) if len(y) > 30]
        path = out / name / f"{take}.wav"
        path.parent.mkdir(parents=True, exist_ok=True)
        wavfile.write(path, measure.RATE, (x / np.abs(x).max() * 0.9).astype(np.float32))
        got[name]["noise"] = near.noise(path, notes)
        path.unlink()
        if name != "recording":
            got[name]["colour"] = near.colour(x, real, notes)
    return got


def tell(shared, root, out, ids):
    reach("curves")
    import moves

    names = sorted(p.name for p in out.iterdir() if p.is_dir() and p.name != "recording" and (p / f"{ids[0]}.npy").exists())
    names.sort(key=lambda n: n != "as_it_is")
    with multiprocessing.get_context("spawn").Pool(8) as pool:
        got = pool.map(one, [(shared, root, out, t, names) for t in ids])
    for sex, who in (("f", "women"), ("m", "men"), ("ke", "the violin")):
        part = [g for g, t in zip(got, ids) if t[0] in sex]
        if not part:
            continue
        crowd = {n: moves.gather([g[n]["moves"] for g in part]) for n in ("recording", *names)}
        real = crowd["recording"]
        far = {n: moves.distances(crowd[n], real) for n in names}
        rows = {"1 movement, mean of all": [np.mean(list(far[n].values())) for n in names]}
        rows |= {f"  {k}": [far[n][k] for n in names] for k in far[names[0]]}
        rows["tremble, middle, cents"] = [np.median(crowd[n]["tremble"]) for n in names]
        # Vibrato's own bend is in the tremble: held notes without one, by the recording, tell it apart; and what the network adds to the pitch asked.
        still = lambda n: [t for g in part for t, v in zip(g[n]["moves"]["tremble"], g["recording"]["moves"]["vibrato depth"]) if v < 15] or [np.nan]
        rows["  in notes without vibrato"] = [np.median(still(n)) for n in names]
        rows["pitch off the recording's, quick part, cents"] = [np.median([v for g in part for v in g[n]["added"]]) for n in names]
        rows["3 colour in time, dB"] = [np.mean([g[n]["colour"]["colour in time"] for g in part]) for n in names]
        rows["  all, dB"] = [np.mean([g[n]["colour"]["all"] for g in part]) for n in names]
        pairs = lambda n: [(a, b) for g in part for a, b in zip(g[n]["swing"], g["recording"]["swing"]) if a is not None and b is not None]
        size = lambda x: np.sqrt((np.abs(x) ** 2).mean())
        rows["vibrato's colour, over the real one's size"] = [np.median([size(a) / size(b) for a, b in pairs(n)]) for n in names]
        rows["  and what it misses it by, dB"] = [np.mean([size(a - b) for a, b in pairs(n)]) for n in names]
        flick = lambda n: np.median([v for g in part for v in g[n]["flicker"]])
        rows["flicker, over the real one's"] = [flick(n) / flick("recording") for n in names]
        for what in ("rise", "dip", "noise at a start"):
            values = lambda n: [v for g in part for v in g[n]["starts"][what]]
            if len(values("recording")) > 7:
                rows[f"2 {what}"] = [moves.apart(values(n), values("recording")) / np.std(values("recording")) for n in names]
        noise = lambda n: np.nanmedian([g[n]["noise"] - g["recording"]["noise"] for g in part], 0)
        for k, what in enumerate(("held low", "held middle", "held high", "change low", "change middle", "change high")):
            rows[f"4 noise {what}, dB"] = [noise(n)[k] for n in names]
        print(f"\n{who}: {len(part)} takes, {len(real['tremble'])} held notes, {len(pairs(names[0]))} with vibrato, {len(still('recording'))} without; recordings: tremble {np.median(real['tremble']):.2f}, without vibrato {np.median(still('recording')):.2f}, flicker {flick('recording'):.2f}")
        print(" " * 44 + "".join(f"{n[:17]:>18}" for n in names))
        for k, v in rows.items():
            print(f"{k:44}" + "".join(f"{x:18.2f}" for x in v))


if __name__ == "__main__":
    way, *rest = sys.argv[1:]
    listed = lambda p: Path(p).read_text().split()
    if way == "pick":
        pick(*map(Path, rest))
    elif way == "sing":
        sing(rest[0], Path(rest[1]), Path(rest[2]), listed(rest[3]), rest[4:])
    elif way == "bow":
        bow(rest[0], rest[1], Path(rest[2]), Path(rest[3]), listed(rest[4]), rest[5:])
    else:
        tell(Path(rest[0]), Path(rest[1]), Path(rest[2]), listed(rest[3]))
