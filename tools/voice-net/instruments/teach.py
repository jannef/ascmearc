"""The performer of `../curves` for players in place of singers: the same network, the same training, other names.

    teach.py train.py SHARED OUT --seed 1 ...        its own words after the script's name
    teach.py judge.py SHARED val OUT ... --only v

Without a graphics card it runs on the processor (`CPU=1`).
"""

import os
import runpy
import sys
from pathlib import Path

CURVES = Path(__file__).resolve().parent.parent / "curves"
sys.path.insert(0, str(CURVES))
import phrases  # noqa: E402

# In place, for `net.py` and `train.py` take the lists themselves. As long as the singers' own, so weights fit.
PLAYERS = ["v1", "v2", "c1", "cP5", "cP6", "cP10", "o1"]
phrases.SINGERS[: len(PLAYERS)] = PLAYERS
phrases.VOWELS[:3] = ["violin", "clarinet", "oboe"]
phrases.MANNERS[:2] = ["normal", "exaggerated"]


def on_processor():
    """`cuda` read as `cpu` by the scripts, which name it."""
    import torch

    torch.cuda.set_per_process_memory_fraction = lambda *_: None
    many = int(os.environ.get("CPU", "4"))
    torch.set_num_threads(many)
    torch.set_num_threads = lambda _: None

    def swap(of):
        def do(self, *a, **k):
            a = tuple("cpu" if x == "cuda" else x for x in a)
            return of(self, *a, **{n: "cpu" if x == "cuda" else x for n, x in k.items()})
        return do

    torch.nn.Module.to = swap(torch.nn.Module.to)
    make = torch.tensor
    torch.tensor = lambda *a, **k: make(*a, **{n: "cpu" if x == "cuda" else x for n, x in k.items()})
    load = torch.load
    torch.load = lambda *a, **k: load(*a, **{**k, "map_location": "cpu"})
    whole = torch.Generator
    torch.Generator = lambda device="cpu": whole("cpu")


if __name__ == "__main__":
    if os.environ.get("CPU"):
        on_processor()
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(CURVES / sys.argv[0])
    runpy.run_path(sys.argv[0], run_name="__main__")
