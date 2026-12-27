"""Which ruler of the noise between the partials is right: made-up voices with a known noise, sung along learned takes' own pitch and loudness.

    python rulers.py SHARED RECORDINGS [--takes 12]

Three voices for each take, each with noise 12, 20, and 30 dB under the partials in every band: `steady` holds the take's middle pitch; `told` follows the pitch
the lessons are told, exactly, as a network does; `uneven` has besides what that pitch misses of the recording's own (`missed`), as a singer does. The rulers:
  own pitch     ../scratch.py: finds the pitch in the sound; all of it (`between`), held notes, and changes of note
  told, windows round_judge.windows: held notes, each window by itself, from 1.2 kHz up
  told, lessons gaps.py: held notes along the told pitch, noise and tone read apart; and the same where the pitch moves
What counts in a verdict is ours less the recording, so a ruler's fault is how much more or less it reads in `uneven` than in `told`, the noise being the same.
"""
import argparse
import csv
import json
import sys
import tempfile
from pathlib import Path

import numpy as np
import soundfile
import torch

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import again  # noqa: E402
import gaps  # noqa: E402
import round_judge  # noqa: E402

scratch = again.tool("scratch")
measure = scratch.measure

RATE, HOP, BANDS, LEVELS, FAST = measure.RATE, measure.HOP, [(200, 1200), (1200, 3000), (3000, 6000)], (12, 20, 30), 25


def smooth(x, rate, high):
    f = np.fft.rfftfreq(len(x), 1 / rate)
    return np.fft.irfft(np.fft.rfft(x) / np.sqrt(1 + (f / high) ** 8), len(x))


def missed(x, straight, sung):
    """What the told pitch misses, in turns of the first partial, at each sample: its first six partials' common lateness, up to 25 Hz."""
    y, seconds, hertz = scratch.along(x, straight)
    whole = len(y) // scratch.POINTS
    n = np.arange(1, 7)
    c = np.fft.rfft(y[: whole * scratch.POINTS].reshape(whole, -1))[:, n]
    step = np.angle(c[1:] * np.conj(c[:-1]))  # from cycle to cycle, so that no weak partial slips a turn
    weight = np.abs(c[1:] * c[:-1])
    late = np.append(0, (step * n * weight).sum(1) / ((n * n * weight).sum(1) + 1e-12)) / (2 * np.pi)
    at = seconds[:: scratch.POINTS][:whole]
    late[~sung[np.minimum((at * 100).astype(int), len(sung) - 1)]] = 0
    rate = 1 / np.median(np.diff(at))
    even = np.arange(0, at[-1], 1 / rate)
    speed = smooth(np.interp(even, at, np.clip(late, -0.06, 0.06)), rate, FAST)  # turns a cycle: 0.06 is a semitone
    return speed, even


def sound(f0, loud):
    """The tone, and the noise shaped as it, for a pitch at each sample."""
    turns = np.cumsum(f0) / RATE
    mouth = lambda f: 0.01 + sum(g / np.sqrt(1 + ((f - at) / w) ** 2) for at, w, g in ((600, 90, 1), (1050, 100, 0.5), (2700, 140, 0.2), (3400, 200, 0.1)))
    tone = np.zeros(len(f0))
    for k in range(1, int(9000 / f0.min()) + 1):
        tone += mouth(k * f0) * k**-0.8 * np.cos(2 * np.pi * k * turns + 0.3 * k * k) * np.clip((9500 - k * f0) / 500, 0, 1)
    f = np.fft.rfftfreq(len(f0), 1 / RATE)
    white = np.fft.rfft(np.random.default_rng(0).standard_normal(len(f0)))
    shape = mouth(f) * np.maximum(f / np.median(f0), 1) ** -0.8
    parts = [np.fft.irfft(white * shape * ((f >= low) & (f < high)), len(f0)) * loud for low, high in ((0, 1200), (1200, 3000), (3000, 12000))]
    return tone * loud, parts


def lessons(x, key, voiced):
    """Noise over tone in each band, held and moving, along a pitch 200 times a second, by the lessons' measure."""
    f0 = torch.tensor(440 * 2 ** ((key - 69) / 12), dtype=torch.float32)
    on = torch.tensor(voiced, dtype=torch.float32)
    held = gaps.held(f0[None], on[None], low=1e9)[0]
    still = -torch.nn.functional.max_pool1d(-on[None, None], 41, 1, 20)[0, 0] > 0.5
    x = torch.tensor(x, dtype=torch.float32)
    x = torch.nn.functional.pad(x, (0, max(0, len(f0) * HOP_ - len(x))))[: len(f0) * HOP_]
    out = []
    for here in (held, still & ~held):
        at, pitch = gaps.places(f0, here)
        if at is None or len(at) < 4:
            out.append(np.full((2, 3), np.nan))
            continue
        y, points, C = gaps.finer(x), at.shape[1] // gaps.CYCLES, gaps.CYCLES
        low = at.long().clamp(0, len(y) - 2)
        y = y[low] + (y[low + 1] - y[low]) * (at - low).float()
        p = torch.fft.rfft(y * torch.hann_window(C * points)).abs().square()
        near, hertz = torch.arange(p.shape[1]) % C, torch.arange(p.shape[1])[None] / C * pitch[:, None].float()
        got = []
        for some in ((near >= C // 4) & (near <= 3 * C // 4), (near <= 1) | (near >= C - 1)):
            sums = [(p * (some[None] & (hertz >= a) & (hertz < b))).sum(1) / (some[None] & (hertz >= a) & (hertz < b)).sum(1).clamp(min=1) for a, b in BANDS]
            got.append([float(10 * torch.log10(s + 1e-12).median()) for s in sums])
        out.append(np.array(got))
    return out


HOP_ = gaps.HOP  # samples a frame of the lessons


def read(x, told, level, notes, folder):
    """All rulers' readings of one sound: name to dB in each band."""
    path = f"{folder}/x.wav"
    soundfile.write(path, x, RATE, subtype="FLOAT")
    np.savez(f"{folder}/x.npz", key=told, level=level)
    own = scratch.scratch(path, notes)
    out = {"own pitch, all": [own[f"{a}-{b}"][0] for a, b in BANDS]}
    if notes is not None:
        out |= {"own pitch, held": own["held"][:3], "own pitch, changes": own["change"][:3]}
    got = np.array(list(round_judge.windows((path, f"{folder}/x.npz")).values()))
    out["told, windows, held"] = [np.nan, *(np.median(got, 0)[1:] if len(got) else (np.nan,) * 2)]
    ok = ~np.isnan(told)
    straight = np.interp(np.arange(len(told)), np.flatnonzero(ok), told[ok])
    t = np.arange(int(len(x) / HOP_)) * HOP_ / RATE * 100
    held, moving = lessons(x, np.interp(t, np.arange(len(told)), straight), ok[np.minimum(t.astype(int), len(ok) - 1)].astype(float))
    return out | {"told, lessons, held": held[0] - held[1], "told, lessons, moving": moving[0] - moving[1]}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("shared", type=Path)
    p.add_argument("recordings", type=Path)
    p.add_argument("--takes", type=int, default=12)
    a = p.parse_args()
    rows = []
    for r in csv.DictReader(open(a.shared / "split.csv")):
        file = a.shared / "curves" / f"{r['id']}.npz"
        if r["part"] == "train" and file.exists() and (a.shared / "scores" / f"{r['id']}.json").exists():
            rows.append((float(np.nanmedian(np.load(file)["key"])), r["id"], r))
    low = sorted(r for r in rows if r[2]["singer"][0] == "m" and 40 <= r[0] <= 52)
    high = sorted(r for r in rows if r[2]["singer"][0] == "f" and r[0] >= 72)
    some = lambda of, n: of[:: max(1, len(of) // n)][:n]
    off, wander = {}, []
    with tempfile.TemporaryDirectory() as folder:
        for sex, of in (("men, E2 to E3", some(low, a.takes)), ("women, C5 up", some(high, max(2, a.takes // 3)))):
            for middle, _, r in of:
                c = np.load(a.shared / "curves" / f"{r['id']}.npz")
                x = soundfile.read(a.recordings / r["file"], always_2d=True)[0].mean(1)[: 10 * RATE]
                key, level = c["key"].astype(float)[: len(x) // HOP], c["level"].astype(float)[: len(x) // HOP]
                notes = [n for n in json.loads((a.shared / "scores" / f"{r['id']}.json").read_text())["notes"]]
                notes = [[100 * n[0], 100 * n[1], n[2]] for n in notes if 100 * n[1] < len(key)] or None
                ok = ~np.isnan(key)
                if ok.sum() < 200:
                    continue
                straight = np.interp(np.arange(len(key)), np.flatnonzero(ok), key[ok])
                t = np.arange(len(key) * HOP) / RATE * 100
                speed, even = missed(x[: len(t)], straight, ok)
                f0 = 440 * 2 ** ((np.interp(t, np.arange(len(key)), straight) - 69) / 12)
                bent = f0 * (1 + np.interp(t / 100, even, speed))
                wander.append([1200 * np.log2(1 + speed[np.interp(even * 100, np.arange(len(ok)), ok) > 0.99]).std()])
                full = np.where(ok & ~np.isnan(level), level - np.nanpercentile(level[ok], 95), -80)
                loud = 10 ** (np.interp(t, np.arange(len(key)), np.convolve(np.pad(full, 2, "edge"), np.ones(5) / 5, "valid")) / 20)
                for kind, pitch in (("steady", np.full(len(t), 440 * 2 ** ((middle - 69) / 12))), ("told", f0), ("uneven", bent)):
                    tone, parts = sound(pitch, loud)
                    told = np.where(ok, middle, np.nan) if kind == "steady" else key
                    clean = tone + 1e-6 * sum(parts)
                    # The noise's strength in each band from the same reading of the noise alone beside the tone alone, both at the steady pitch: 0 there would be as strong as the partials.
                    t_, n_ = (lessons(z, np.full(int(len(z) / HOP_), middle), np.interp(np.arange(int(len(z) / HOP_)) * HOP_ / RATE * 100, np.arange(len(ok)), ok) > 0.99)[0] for z in (steady_tone if kind != "steady" else tone, sum(parts)))
                    if kind == "steady":
                        steady_tone = tone
                    gain = [10 ** ((t_[1][b] - n_[0][b]) / 20) for b in range(3)]
                    for down in LEVELS:
                        got = read(clean + 10 ** (-down / 20) * sum(g * q for g, q in zip(gain, parts)), told, level, notes, folder)
                        for name, v in got.items():
                            off.setdefault((sex, name, kind, down), []).append(np.array(v, float))
    print("what the told pitch misses: the middle take", np.median(wander).round(1), "cents, the worst", np.max(wander).round(1))
    names = list(dict.fromkeys(k[1] for k in off))
    for sex in dict.fromkeys(k[0] for k in off):
        print(f"\n{sex}, {len(off[sex, names[0], 'steady', 12])} takes; dB in three bands, the middle over takes")
        print(f"{'':24}{'steady at -12':>20} | read lower for -20, -30 (8, 18 is right) | told less steady at -12, -20, -30 | uneven less told at -12, -20, -30")
        for name in names:
            m = lambda kind, down: np.array(off[sex, name, kind, down])
            mid = lambda q: " ".join(f"{v:5.1f}" for v in np.nanmedian(q, 0)) if np.isfinite(q).any() else "    -"
            print(f"{name:24}{mid(m('steady', 12)):>20} | " + "; ".join(mid(m("steady", 12) - m("steady", d)) for d in (20, 30)) + " | " + "; ".join(mid(m("told", d) - m("steady", d)) for d in LEVELS) + " | " + "; ".join(mid(m("uneven", d) - m("told", d)) for d in LEVELS))


if __name__ == "__main__":
    import warnings

    warnings.filterwarnings("ignore")
    main()
