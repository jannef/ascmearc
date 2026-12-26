"""The performer's curves for whole takes from their notes alone, the truest of 16 draws for each breath, for `calm.py play ... --curves FOLDER`.

    perform.py draw RUN SHARED SEED FOLDER ID...
    perform.py others PROOF/result.json TAKE_PREFIX LEARNED_PREFIX...         what other real breaths of the player have in movement against these, and a
"""

import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "instruments"), str(HERE.parent / "curves")]


def draw(run, shared, seed, folder, *ids):
    import judge
    from breath import DRAWS, stray
    from tuning import quick, still, tuned

    plain, lost = judge.perform, []

    def truest(net, phrases, seed, heat, device, who=None):
        out = []
        for k, p in enumerate(phrases):
            out.append(min(plain(net, [p] * DRAWS, 1000 * seed + k, heat, device, who), key=lambda x: stray(p.notes, x)))
            t = np.arange(len(out[-1])) * 2 + 0.5
            out[-1][:, 0] = tuned([[(on - 0.5) / 2, (end - 0.5) / 2, key] for on, end, key in p.notes], out[-1][:, 0])
            for on, end, key in p.notes:
                inside = (t >= on + 0.35 * (end - on)) & (t < max(on + 0.8 * (end - on), on + 0.35 * (end - on) + 2))
                lost.append(abs(np.median(out[-1][inside, 0]) - key))
        return out

    judge.perform = truest
    import ear

    shared, folder = Path(shared), Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    for take in ids:
        score = json.loads((shared / "scores" / f"{take}.json").read_text())
        lost.clear()
        x = ear.performed(run, shared, take, 0, len(np.load(shared / "curves" / f"{take}.npz")["key"]), int(seed))
        notes = [[100 * on, 100 * end, key] for on, end, key, *_ in score["notes"]]
        x[:, 0] = still(notes, quick(notes, x[:, 0])) + score["tuning"]
        np.savez(folder / f"{take}.curves.npz", x=x)
        print(take, len(lost), "notes, over a semitone astray in the middle:", sum(v > 1 for v in lost), "the furthest", round(float(max(lost)), 2))


def others(result, these, *known):
    import near

    done = json.loads(Path(result).read_text())
    crowd = lambda side, starts: near.crowd([d["sides"][side]["moves"] for d in done if d["id"].startswith(tuple(starts))])
    real = crowd("real", [these])
    print("a", round(near.distance(crowd("a", [these]), real)[0], 2), "b", round(near.distance(crowd("b", [these]), real)[0], 2), "other real breaths", round(near.distance(crowd("real", known), real)[0], 2))


if __name__ == "__main__":
    {"draw": draw, "others": others}[sys.argv[1]](*sys.argv[2:])
