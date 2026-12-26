"""A trained rung sings curves (`../FORMAT.md`).

    python sing.py CHECKPOINT SHARED OUT --takes ID...        the measured curves of these takes, each to its
                                                              recording's own path under OUT
    python sing.py CHECKPOINT SHARED OUT --sung NAME...    what the performer sang, sung/NAME.npz
        [--performed DIR]    the takes with the performer's curves, DIR/ID.npz, in place of the measured
        [--dull]             brightness held at the singers' usual: what the score owes to that curve
        [--who f1:1,f3:0.5]  whose voice: shares of the singers' places, or one of ours in singers.toml (else the take's own singer)

Prints how many seconds of sound a second of work makes.
"""
import argparse
import csv
import json
import pathlib
import time
import tomllib

import numpy as np
import soundfile
import torch

import hybrid
from limit import limited
from measure import HOP, RATE

OURS = tomllib.loads((pathlib.Path(__file__).parent / "singers.toml").read_text())
SAID = {"ah": 0, "eh": 1, "ee": 2, "oh": 3, "ooh": 4}


def on_frames(curves, vowels, end):
    """The curves at the net's frames: f0, level, bright, voiced, and the vowels' shares."""
    count = int(end * RATE) // HOP
    t = np.arange(count) * HOP / RATE
    at = np.arange(len(curves["key"])) / 100
    key = np.asarray(curves["key"], float)
    known = np.isfinite(key)
    draw = lambda y: np.interp(t, at, np.nan_to_num(np.asarray(y, float)))
    f0 = 440 * 2 ** ((np.interp(t, at[known], key[known]) - 69) / 12)
    voiced = (np.interp(t, at, known.astype(float)) > 0.5).astype(float)
    shares = np.zeros((count, hybrid.VOWELS))
    shares[:, SAID[vowels[0]]] = 1
    for start, vowel, over in vowels[1]:
        x = np.clip((t - start) / over, 0, 1)
        x = (x * x * (3 - 2 * x))[:, None]
        shares = shares * (1 - x) + np.eye(hybrid.VOWELS)[SAID[vowel]] * x
    tensor = lambda y: torch.tensor(y, dtype=torch.float32, device="cuda")[None]
    return [tensor(y) for y in (f0, draw(curves["level"]), draw(curves["bright"]), voiced, shares)]


def load(checkpoint):
    state = torch.load(checkpoint)
    five, hybrid.CONTROLS = hybrid.CONTROLS, 4 + hybrid.VOWELS + len(state.get("more", ()))  # `said.py`'s have more vowels
    voice = hybrid.Voice(state["kind"], len(state["singers"]), state.get("chance", 0), state.get("press", False), state.get("still", 0), state.get("airy", False), state.get("reach", False), state.get("ceiling", False)).cuda().eval()
    hybrid.CONTROLS = five
    voice.more = state.get("more", [])
    voice.load_state_dict(state["net"])
    voice.guard = state["kind"] == "free"
    voice.beyond = OURS["reach"] if voice.guard else None
    rest = state.get("rest", 0.0)
    voice.rest = rest.cuda() if torch.is_tensor(rest) else rest
    return voice, state["singers"]


def place(who, singers):
    """Shares of the singers' places: `f1:1,f3:0.5` is two thirds f1."""
    shares = torch.zeros(1, len(singers), device="cuda")
    for part in who.split(","):
        name, _, share = part.partition(":")
        shares[0, singers.index(name)] = float(share or 1)
    return shares / shares.sum()


def changes(notes, key, seed):
    """When a note follows another within 0.15 s, by how many semitones, and with what luck: [(s, step, luck)]. `notes`: (from, to, key), s; `key`: the sung
    pitch each 1/100 s. The moment is where that passes half-way, sought from 0.15 s before the note to 0.2 s after."""
    out, dice = [], np.random.default_rng([seed, 4391])  # its own dice: the voice's other draws stay as they are
    for (_, off, old), (on, to, new) in zip(notes, notes[1:]):
        if on - off >= 0.15 or old == new:
            continue
        a, b = (max(round(100 * x), 0) for x in (on, to))
        middle = (old + new) / 2 + np.median(key[a : max(b, a + 1)] - new)
        near = [t for t in range(max(a - 15, 0), min(a + 20, len(key)) - 1) if (key[t] - middle) * (key[t + 1] - middle) <= 0 < (key[t + 1] - key[t]) * (new - old)]
        out.append((min(near, key=lambda t: abs(t - a)) / 100 if near else on, new - old, float(dice.normal())))
    return out


def usual(shared, rows, who, vowel, manners=("vibrato", "slow_forte", "forte")):
    """The performer's level and brightness are off a take's own middle: that middle, as these singers'
    training takes on this vowel have it."""
    found = {}
    for part in who.split(","):
        name, _, share = part.partition(":")
        own = [r["id"] for r in rows.values() if r["part"] == "train" and r["singer"] == name and r["manner"] in manners]
        own = [i for i in own if SAID[vowel] == "aeiou".find(rows[i]["vowel"])] or own
        middle = []
        for i in own:
            c = np.load(shared / "curves" / f"{i}.npz")
            heard = np.isfinite(c["key"]) & (c["level"] > c["level"].max() - 25)
            middle.append([np.median(c["level"][heard]), np.median(c["bright"][heard])])
        found[name] = (np.median(middle, 0), float(share or 1))
    return sum(m * s for m, s in found.values()) / sum(s for _, s in found.values())


def main():
    parser = argparse.ArgumentParser()
    for name in ("checkpoint", "shared", "out"):
        parser.add_argument(name)
    parser.add_argument("--takes", nargs="*", default=[])
    parser.add_argument("--sung", nargs="*", default=[])
    parser.add_argument("--who", help="shares, as `f1:0.5,f9:0.5`, or a name in singers.toml")
    parser.add_argument("--performed")
    parser.add_argument("--lift", type=float, default=0, help="dB of loudness more: 25.84 makes again what was sung until 2026-12-26 01:32, by a fault")
    parser.add_argument("--heat", type=float, default=1.0, help="how much of the chance a network with life is given")
    parser.add_argument("--stray", type=float, default=0.0, help="how far from the usual voice one draw may stand (noises that hold still)")
    parser.add_argument("--slow", type=float, default=0.0, help="the chance smoothed over so many frames of 5 ms")
    parser.add_argument("--breath", type=float, default=0.0, help="dB laid on the breath by hand, not learned")
    parser.add_argument("--size", type=float, help="`free` alone: a mouth so much larger than the singer's")
    parser.add_argument("--beyond", action="store_true", help="sing also what lies outside the lessons")
    parser.add_argument("--stir", action="store_true", help="men's breath rises at changes of note: on trial")
    parser.add_argument("--dull", action="store_true")
    parser.add_argument("--chance", type=int, default=1, help="another breath, and another start of the cycles")
    a = parser.parse_args()
    torch.cuda.set_per_process_memory_fraction(0.12)
    shared, out = pathlib.Path(a.shared), pathlib.Path(a.out)
    voice, singers = load(a.checkpoint)
    voice.heat, voice.stray, voice.breath = a.heat, a.stray, a.breath
    voice.slow = a.slow
    rows = {r["id"]: r for r in csv.DictReader(open(shared / "split.csv"))}
    made, begun = 0, time.time()
    for name in a.takes + a.sung:
        sung = name in a.sung
        file = f"{name}.npz"
        curves = dict(np.load(pathlib.Path(a.performed) / file if a.performed else shared / ("sung" if sung else "curves") / file))
        score = shared / ("sung" if sung else "scores") / f"{name.split('-')[0]}.json"
        score = json.loads(score.read_text()) if score.exists() else {}
        end = len(curves["key"]) / 100
        vowel = score.get("vowel") or dict(zip("aeiou", SAID))[rows[name]["vowel"]]
        ours = OURS.get(a.who, {})
        given = on_frames(curves, (vowel, score.get("says", [])), end)
        who = ours.get("who") or a.who or score.get("singer") or rows[name]["singer"]
        voice.net.size = a.size or ours.get("size", 1.0)
        voice.breath = a.breath + ours.get("breath", 0.0)
        level, bright = (float(x) for x in usual(shared, rows, ours.get("usual", who), vowel))
        if "bright" in ours:
            bright = min(max(bright + ours["bright"], -18.2), -5.5)
        if sung or a.performed:
            given[1], given[2] = given[1] + level, given[2] + bright
        given[1] = given[1] + a.lift
        if a.dull:
            given[2] = torch.full_like(given[2], bright)
        if not a.beyond:
            hybrid.known(*given[:4])
        who = place(who, singers)
        voice.stir = OURS["stir"] if a.stir and sum(float(x) for x, name in zip(who[0], singers) if name[0] == "m") > 0.5 else None
        known = np.isfinite(curves["key"])
        line = np.interp(np.arange(len(known)), np.flatnonzero(known), curves["key"][known])
        torch.manual_seed(a.chance)
        with torch.no_grad():
            y = voice(*given, who, changes=changes(score.get("notes", []), line, a.chance))[0].cpu().numpy()
        path = out / f"{name}.wav" if sung else out / rows[name]["file"]
        path.parent.mkdir(parents=True, exist_ok=True)
        soundfile.write(path, limited(y, RATE), RATE, subtype="FLOAT")
        made += end
    print(f"{made:.1f} s of sound in {time.time() - begun:.1f} s")


if __name__ == "__main__":
    main()
