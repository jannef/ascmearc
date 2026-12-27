"""How a performer lands on long notes after a leap of 5 semitones and more, on made lines no one learned from: off by over 0.3 semitones at 40 to 90 ms, and in the middle.

    FAMILY=winds LOUD=1 REACH=24 MADE=winds.npz [STRAIGHT=1] leaps.py SHARED RUN...        8 draws, each as it comes; the processor
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import teach  # noqa: E402
import torch  # noqa: E402
from judge import frames, open_net, perform  # noqa: E402

torch.set_num_threads(4)
made = [p for p in teach.phrases.load(sys.argv[1], {"val"}) if p.group == "made"]
for run in sys.argv[2:]:
    net, off = open_net(run, made[0].score.shape[1], "cpu"), []
    for draw in range(8):
        for p, x in zip(made, perform(net, made, 1000 * draw + 3, 1.0, "cpu")):
            x = frames(x)[:, 0]
            for (_, end, before), (a, b, key) in zip(p.notes, p.notes[1:]):
                if b - a >= 25 and a - end < 15 and abs(key - before) >= 5:
                    off.append((abs(np.median(x[int(a) + 4 : int(a) + 9]) - key), abs(np.median(x[int(a + 0.35 * (b - a)) : int(a + 0.8 * (b - a)) + 2]) - key)))
    early, middle = (np.array(off) > 0.3).mean(0)
    print(f"{run}: {len(off)} notes, over 0.3 at 40 to 90 ms {early:.1%}, in the middle {middle:.1%}")
