"""Whole takes by the performer's curves on our own instrument, for `hear.py`; no recording is used, only the notes' times. STOPPED=1, WITHIN=1: see `ear.performed`.

    perform.py PLAY PATCHES SHARED LIST RUN SEED FOLDER ID...
"""

import csv
import json
import os
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ear  # noqa: E402
import proof  # noqa: E402
from proof import measure  # noqa: E402

if __name__ == "__main__":
    play, patches, shared, listing, run, seed, folder, *ids = sys.argv[1:]
    shared, folder = Path(shared), Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    rows = {r["id"]: r for r in csv.DictReader(open(listing))}
    for take in ids:
        score = json.loads((shared / "scores" / f"{take}.json").read_text())
        notes = [[round(100 * a), round(100 * b), k + score["tuning"]] for a, b, k in score["notes"]]
        count = len(np.load(shared / "curves" / f"{take}.npz")["key"])
        drawn = ear.performed(run, shared, take, 0, count, int(seed), stopped=bool(os.environ.get("STOPPED")), within=bool(os.environ.get("WITHIN")))
        drawn[:, 0] += score["tuning"]
        wav = folder / f"{take}.wav"
        proof.by_curves(play, f"{patches}:{proof.PATCH[rows[take]['instrument']]}", "solo", notes, drawn, wav)
        np.save(folder / f"{take}.npy", proof.fit(measure.read(wav), count).astype(np.float32))
        np.savez(folder / f"{take}.curves.npz", x=drawn)
        print(take, "played", flush=True)
