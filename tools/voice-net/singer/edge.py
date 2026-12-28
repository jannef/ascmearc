"""The last round's lessons with brightness counted as today's performer and mouth count it: over 1500 Hz, whatever the pitch.

    edge.py SHARED MATERIAL.pt OLD_SHARED OLD_MATERIAL.pt OUT_SHARED OUT_MATERIAL.pt

`again.py` had counted it over an edge that moves with the pitch, from 600 Hz up. A voice is told one brightness together with the mouth, so all three must count alike. The moving count stays in the
material as `clear`, for the curves moved up (`train.py`, `Takes.over`).
"""
import glob
import shutil
import sys
from pathlib import Path

import numpy as np
import torch

shared, material, old_shared, old_material, out, out_material = sys.argv[1:]
shared, old_shared, out = Path(shared), Path(old_shared), Path(out)
(out / "curves").mkdir(parents=True)  # never over one that is there
shutil.copytree(shared / "scores", out / "scores")
shutil.copy(shared / "split.csv", out)
for f in sorted((shared / "curves").glob("*.npz")):
    now, was = dict(np.load(f)), np.load(old_shared / "curves" / f.name)
    assert (now["level"] == was["level"]).all()
    np.savez_compressed(out / "curves" / f.name, **now | {"bright": was["bright"]})
parts = sorted(glob.glob(f"{material}.*"))
for part in parts:
    end = part.rsplit(".", 1)[1]
    now, was = (torch.load(p, weights_only=False) for p in (part, f"{old_material}.{end}"))
    for t, o in zip(now, was, strict=True):
        assert t["id"] == o["id"] and torch.equal(t["f0"], o["f0"])
        t["clear"], t["bright"] = t["bright"], o["bright"]
    torch.save(now, f"{out_material}.{end}")
    print(part, len(now), flush=True)
