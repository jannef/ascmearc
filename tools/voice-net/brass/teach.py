"""`../instruments/teach.py` for the players of brass: other names in the performer's lists, begun from the clarinet's performer, and told how loud.

    teach.py train.py SHARED OUT --seed 1 --from BEST.pt        on the processor with CPU=3; LOUD=1: told how loud

**Told how loud** (`TOLD`): the score's own dynamic, in tens of dB over this player's mezzo-forte **at that key**, now and at the next note
(at one mark a horn's low notes are 20 dB under its high ones: told plain dB it would hear every low note as soft). A lesson's is measured: its notes' loudness, evened over a second and a half to either
side as a mark over notes is, so that how one note stands beside the next stays the performer's to choose. The curves of loudness and brightness are then the real dynamic's: over the player's mezzo-forte, not the take's middle.
Single notes give the range, for music for a small group is played at one loudness. One collection of them (I) was levelled file by file by who made it: there the mark in the file's name is told, `MARK` dB.
"""

import csv
import json
import os
import re
import runpy
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
import phrases  # noqa: E402

PLAYERS = ["hI", "hV", "h11", "p1", "f1", "b2", "b3", "t3", "u3", "h9", "oI", "pI", "pJ", "pR", "pV", "tI", "tO", "tV", "uI", "uV"]
KINDS = ["baritone", "horn", "flugelhorn", "trumpet", "trombone", "tuba"]
MARK = {"pp": -7.0, "mf": 0.0, "n": 10.5}  # dB of real dynamic (n: ff): one horn is -33, -26 and -15 bright at the three, the other 1.0 brighter for each dB (86 notes)
TOLD = slice(-8, -6)  # two of the manners' places, which no player of brass has
EVEN = 150  # frames to either side
phrases.SINGERS[: len(PLAYERS)] = PLAYERS
assert len(phrases.VOWELS) == len(KINDS)
phrases.VOWELS[:] = KINDS
phrases.MANNERS[:2] = ["normal", "exaggerated"]  # as `../instruments/teach.py` has them; it bears this file's name, so it is only opened by the script below


def of_notes(notes, loud, steps):
    """What is told at each of a phrase's steps, `notes` (on, off, key; frames) having the dynamics `loud`: this note's and the next one's."""
    t = np.arange(steps) * phrases.STEP + (phrases.STEP - 1) / 2
    now = np.clip(np.searchsorted(notes[:, 0], t, side="right") - 1, 0, len(notes) - 1)
    return np.stack([loud[now], loud[np.minimum(now + 1, len(notes) - 1)]], 1).astype(np.float32) / 10


def evened(notes, own):
    """Each note's loudness with its neighbours', by how long each sounds within `EVEN`."""
    share = np.array([[max(0.0, min(b, d + EVEN) - max(a, c - EVEN)) for a, b, _ in notes] for c, d, _ in notes])
    return share @ own / share.sum(1)


def apart(take):
    """What of a player was levelled apart from the rest: a mark's files, a take of music, or nothing."""
    kind = re.match(r"[a-z]I(pp|mf|n)", take)
    return kind[1] if kind else "" if re.match(r"[a-z][A-Z]", take) else take


def told():
    """`phrases.of_take`, whose curves stand over the player's mezzo-forte and whose score says how loud."""
    plain, known = phrases.of_take, {}

    def middles(row, shared):
        """Each note's loudness and brightness, the first half of what is held."""
        notes = np.array(json.loads((shared / "scores" / f"{row['id']}.json").read_text())["notes"]) * [100, 100, 1]
        data = np.load(shared / "curves" / f"{row['id']}.npz")
        held = [slice(int(a + 0.1 * (b - a)), int(a + 0.6 * (b - a)) + 1) for a, b, _ in notes]
        return np.array([[np.nanmedian(data[k][h]) for k in ("level", "bright")] for h in held]), notes, data

    def usual(row, shared):
        """The player's mezzo-forte: at each key how loud (a curve through all its notes, the marks or the takes apart), the middle of it, and how bright."""
        if row["singer"] not in known:
            rows = [r for r in csv.DictReader(open(shared / "split.csv")) if r["singer"] == row["singer"]]
            learned = [r for r in rows if r["part"] == "train"] or rows
            got = [(middles(r, shared), apart(r["id"])) for r in learned]
            names = sorted({name for _, name in got})
            key = np.concatenate([g[1][:, 2] for g, _ in got])
            level, bright = np.concatenate([g[0] for g, _ in got]).T
            of = np.concatenate([[names.index(name)] * len(g[1]) for g, name in got])
            ok = np.isfinite(level) & np.isfinite(bright)
            high = (key - 60) / 12
            shape = np.stack([high, high**2], 1) if re.match(r"[a-z][A-Z]", row["id"]) else high[:, None]  # chorale parts are narrow
            fit = np.linalg.lstsq(np.concatenate([shape, np.eye(len(names))[of]], 1)[ok], level[ok], rcond=None)[0]
            by_key = lambda k, fit=fit[: shape.shape[1]]: sum(f * ((k - 60) / 12) ** (n + 1) for n, f in enumerate(fit))
            mf = ok & (of == names.index("mf")) if "mf" in names else ok
            known[row["singer"]] = by_key, dict(zip(names, fit[shape.shape[1] :])), float(np.median(by_key(key[ok]))), float(np.median(bright[mf]))
        return known[row["singer"]]

    def of_take(row, shared):
        single = re.match(r"[a-z][A-Z]", row["id"])
        by_key, own_level, middle, bright = usual(row, shared)
        name = apart(row["id"])
        if single:
            _, notes, data = middles(row, shared)
            sung = np.zeros(len(data["key"]), bool)
            for on, off, _ in notes:
                sung[int(on) : int(off)] = True
            level = np.median(data["level"][sung])
            loud = sung & (np.maximum(data["level"] - level, phrases.FLOOR) > -22)
            over = np.array([level - own_level[name] - middle + MARK.get(name, 0.0), np.median(data["bright"][loud]) - bright])
        for p in plain(row, shared):
            if single:
                heard = p.curves[:, 1] > phrases.FLOOR + 0.5
                p.curves[heard, 1] = np.maximum(p.curves[heard, 1] + over[0], phrases.FLOOR)
                p.curves[:, 2] += over[1]
            t = np.arange(len(p.curves)) * phrases.STEP
            own = [p.curves[(t >= a + 0.1 * (b - a)) & (t <= max(a + 0.6 * (b - a), a + 0.1 * (b - a) + 2)), 1] for a, b, _ in p.notes]
            own = np.array([np.median(o) if len(o) else 0.0 for o in own]) - by_key(p.notes[:, 2]) + middle
            p.score[:, TOLD] = of_notes(p.notes, evened(p.notes, own), len(p.score))
            yield p

    phrases.of_take = of_take


if os.environ.get("LOUD"):
    told()

if __name__ == "__main__":
    if os.environ.get("CPU"):
        import teach as reeds  # this file is __main__ here

        reeds.on_processor()
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(HERE.parent / "curves" / sys.argv[0])
    runpy.run_path(sys.argv[0], run_name="__main__")
