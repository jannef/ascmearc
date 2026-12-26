"""`../instruments/teach.py` for the players of brass: other names in the performer's lists, begun from the clarinet's performer.

    teach.py train.py SHARED OUT --seed 1 --from BEST.pt        on the processor with CPU=3
"""

import os
import runpy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "instruments"), str(HERE.parent / "curves")]
import phrases  # noqa: E402

import teach as reeds  # noqa: E402

PLAYERS = ["v1", "v2", "h11", "p1", "f1", "b2", "b3", "t3", "u3", "h9"]  # the horn's in the clarinet's place
KINDS = ["baritone", "horn", "flugelhorn", "trumpet", "trombone", "tuba"]
phrases.SINGERS[: len(PLAYERS)] = PLAYERS
assert len(phrases.VOWELS) == len(KINDS)
phrases.VOWELS[:] = KINDS

if __name__ == "__main__":
    if os.environ.get("CPU"):
        reeds.on_processor()
    sys.argv = sys.argv[1:]
    sys.argv[0] = str(HERE.parent / "curves" / sys.argv[0])
    runpy.run_path(sys.argv[0], run_name="__main__")
