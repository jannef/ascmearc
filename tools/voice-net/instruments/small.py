"""`../singer/train.py` for a `free` network of another size: NODES=104 (half the weights of the usual 144), 72 (a quarter).

    NODES=104 small.py MATERIAL OUT NAME free SEED ...      train.py's own words
"""

import os
import runpy
import sys
from pathlib import Path

SINGER = Path(__file__).resolve().parent.parent / "singer"
sys.path.insert(0, str(SINGER))
import hybrid  # noqa: E402


def sized(nodes):
    """`hybrid.Reach` made of so many nodes from here on, for `Voice` has no word for it."""
    _, who, chance = hybrid.Reach.__init__.__defaults__
    hybrid.Reach.__init__.__defaults__ = (int(nodes), who, chance)


if __name__ == "__main__":
    sized(os.environ["NODES"])
    sys.argv[0] = str(SINGER / "train.py")
    runpy.run_path(sys.argv[0], run_name="__main__")
