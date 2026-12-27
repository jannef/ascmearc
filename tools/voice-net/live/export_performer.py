"""Writes the performer and some breaths for the Rust trial, and what PyTorch makes of them, on the processor.

    python export_performer.py RUN OUT NOTES.json     NOTES: a list of [who, manner, [[on, off, key], ...]], seconds

None of the files may enter the repository, but for made-up NOTES.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "curves"))

from phrases import LEAD, STEP, TAIL, Phrase, knows
from judge import open_net, perform
from sing import blend

run, out, asked = sys.argv[1], Path(sys.argv[2]), json.loads(Path(sys.argv[3]).read_text())
torch.set_num_threads(1)


def raw(*all_):
    return b"".join(np.ascontiguousarray(np.asarray(x), "<f4").tobytes() for x in all_)


breaths = []
for who, manner, notes in asked:
    notes = np.array(notes, float) * [100, 100, 1]
    notes[:, :2] += LEAD - int(notes[0, 0])
    length = (int(notes[-1, 1]) + TAIL) // STEP * STEP
    breaths.append((who, Phrase("", "", "", 0, notes, *knows(notes, length, "ah", manner), None)))
known = breaths[0][1].score.shape[1]
net = open_net(run, known, "cpu").eval()
state = {k: v.detach().numpy() for k, v in net.state_dict().items()}
layers = net.rnn.num_layers
hidden = net.rnn.hidden_size
with open(out / "performer.bin", "wb") as f:
    f.write(struct.pack("<4I", known + 8, hidden, layers, net.leave.out_features))
    f.write(raw(state["enter.weight"], state["enter.bias"]))
    for k in range(layers):
        for side in ("ih", "hh"):
            f.write(raw(state[f"rnn.weight_{side}_l{k}"], state[f"rnn.bias_{side}_l{k}"]))
    # The score's columns first: the draws share them.
    f.write(raw(np.concatenate([state["leave.weight"][:, hidden:], state["leave.weight"][:, :hidden]], 1), state["leave.bias"]))
with open(out / "breaths.bin", "wb") as f:
    f.write(struct.pack("<I", len(breaths)))
    for who, p in breaths:
        place = blend(net, who)
        x = perform(net, [p], 1, 1.0, "cpu", place)[0]
        x = np.concatenate([np.tile([[p.now[0], -30.0, 0.0]], (3, 1)), x]).astype(np.float32)
        y = torch.tensor(x)[None]
        with torch.no_grad():
            h = net.heard(y[:, 2:-1], (y[:, 1:-2], y[:, :-3]), torch.tensor(p.now)[None])
            told = net(torch.tensor(p.score)[None], place[:, None].expand(-1, len(p.now), -1), h)[0][0].numpy()
        f.write(struct.pack("<4I", len(p.notes), len(p.now), known, place.shape[1]))
        f.write(raw(p.notes, place[0], p.score, p.now, x))
        f.write(struct.pack("<I", told.size) + raw(told))
print(len(breaths), "breaths,", sum(len(p.now) for _, p in breaths) / 50, "s")
