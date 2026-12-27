"""Takes with their brightness measured anew over the edge that moves with the pitch (`../curves/measure.py`), in a new folder; sounds, scores and list are links.

    anew.py SHARED OUT
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "curves"))
import measure  # noqa: E402


def main(shared, out):
    shared, out = Path(shared).resolve(), Path(out)
    (out / "curves").mkdir(parents=True, exist_ok=True)
    for name in ("sound", "scores", "split.csv"):
        if not (out / name).exists():
            (out / name).symlink_to(shared / name)
    changed = []
    for path in sorted((shared / "curves").glob("*.npz")):
        was = dict(np.load(path))
        if not (shared / "sound" / f"{path.stem}.npy").exists():
            print("no sound:", path.stem)
            continue
        _, bright = measure.level_and_bright(np.load(shared / "sound" / f"{path.stem}.npy").astype(float), was["key"].astype(float))
        count = len(was["bright"])
        assert len(bright) >= count - 2, path.stem  # a cut take may end a frame early
        bright = np.pad(bright, (0, max(0, count - len(bright))), mode="edge")
        bright = bright[:count].astype(was["bright"].dtype)
        changed.append(float((np.abs(bright - was["bright"]) > 1).mean()))
        np.savez(out / "curves" / path.name, **(was | {"bright": bright}))
    print(out, len(changed), f"takes, {100 * np.mean(changed):.1f} % of the frames changed by over 1 dB")


if __name__ == "__main__":
    main(*sys.argv[1:])
