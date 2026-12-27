"""Writes a performer as the game reads it (crates/ascmearc-neural/src/file.rs).

    python game_file.py CHECKPOINT OUT.net [--without FROM TO]...

`--without`: columns of the score that are told as 0 whenever it plays; the game has no room for them.
A performer whose lessons told it of wider leaps, or whose last layer is handed the distance (`../brass/teach.py`), says so in the `how.json` beside it; its file is of kind 4 and holds the bounds.
`--loud`, or `loud` in its `how.json`: one of the winds or the brass, told a note's dynamic and the next one's in the manner's columns 8 and 9; they are written last, after the 14 that never change.
No weights may enter the repository from here: whoever ships a file does that on `main`.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np
import torch

NOTES, HEARD, PART = 27, 9, 10


def main():
    path, out, *more = sys.argv[1:]
    state = torch.load(path, map_location="cpu", weights_only=True)
    state = state.get("model", state.get("net", state))
    state = {k: v.numpy().astype(np.float32) for k, v in state.items() if torch.is_tensor(v)}
    place = state["who.weight"].shape[1]
    hidden, known = state["enter.weight"].shape
    score = known - place - HEARD
    how = Path(path).with_name("how.json")
    how = json.loads(how.read_text()) if how.exists() else {}
    reach, straight = int(how.get("reach") or 0), state["leave.weight"].shape[1] - hidden - score
    assert straight == bool(how.get("straight")), "how.json tells of another last layer"
    assert reach or not straight, "handed the distance, but its bounds are not known"
    gone = [k for i, x in enumerate(more) if x == "--without" for k in range(int(more[i + 1]), int(more[i + 2]))]
    own = [k for k in range(score) if k not in gone]
    if how.get("loud") or "--loud" in more:
        assert score == NOTES + 16 and not gone
        own = [k for k in own if k not in (NOTES + 8, NOTES + 9)] + [NOTES + 8, NOTES + 9]
    enter = np.concatenate([state["enter.weight"][:, own], state["enter.weight"][:, score:]], 1)
    # The score's columns first: the draws share them. Then the distance, if it has it, then the nodes.
    leave = np.concatenate([state["leave.weight"][:, hidden:][:, [*own, *range(score, score + straight)]], state["leave.weight"][:, :hidden]], 1)
    layers = sum(k.startswith("rnn.weight_ih") for k in state)
    all_ = [enter, state["enter.bias"]]
    for k in range(layers):
        all_ += [state[f"rnn.{what}_{side}_l{k}"] for side in ("ih", "hh") for what in ("weight", "bias")]
    all_ += [leave, state["leave.bias"]]
    sizes = [score - len(gone) - NOTES, place, hidden, layers, leave.shape[0] // PART]
    # Kind 4: then how far a leap is told, how far the distance is heard, and whether the last layer has it.
    head = [2, 1, 4, *sizes, reach, reach, straight] if reach else [2, 1, 2, *sizes]
    data = b"NEUR" + struct.pack(f"<{len(head)}I", *head) + b"".join(np.asarray(x, "<f2").tobytes() for x in all_)
    hash_ = 0xCBF29CE484222325
    for byte in data:
        hash_ = (hash_ ^ byte) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    Path(out).write_bytes(data + struct.pack("<Q", hash_))
    print("manner, place, nodes, layers, parts:", sizes, f"; leap, own, straight: {head[8:]}" if reach else "")


if __name__ == "__main__":
    main()
