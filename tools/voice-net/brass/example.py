"""A small performer of made-up weights whose last layer is handed the distance still to go (`teach.straight`), and what it answers to a short phrase: for the game's player to be held against.

    LOUD=1 REACH=24 STRAIGHT=1 example.py OUT          OUT.json

In OUT.json: `sizes` (manner, place, nodes, layers, parts); `leap` and `distance`, the two bounds in semitones; `weights`, all of them in the game file's order (`../live/game_file.py`), rounded to 16 bits:
enter, its bias, for each layer the gates' into, bias, own, bias, then the last layer, whose columns are what the notes tell and the manner, **then the distance, then the nodes**, and its bias.
The phrase: `notes` (on, off in seconds, key), `manner` (a row a note), `place`, and `curves`, the steps it is to believe it played (key, dB, dB): before step k it hears steps k-1, k-2, k-3, and before the first the first note's key, -30, 0.
The answers, a row a step: `told` (what the notes tell, then the manner), `heard` (its nine numbers; the first is the distance), `out` (for each part: weight, middle (3), spread (3), how they hang together (3)), before anything is drawn.
How loud it is meant: `dynamic`, dB a note (what `group.TELL` makes of our marks). It is told in the manner's columns 8 and 9 of 16, this note's and the next one's, in tens of dB; and what the performer draws is only its own departure from it.
`laid` is what `curves` then stand for (`teach.whole`): the dynamic of each step's note, a mean of five steps, is added to the loudness where that is over -29 (never under -30), and `brighter` times as much to the brightness.
In the mix the sound comes back from the real dynamic to our mark: `gain`, dB at each step, for notes marked `marks`: a note's mark less the real dynamic it stands for (`group.MARKS`, `group.DYNAMIC`, the ends held), at the note's middle, straight from one middle to the next, held before the first and after the last.
"""

import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import teach  # noqa: E402
import torch  # noqa: E402
from bars import DYNAMIC, MARKS  # noqa: E402
from net import Performer  # noqa: E402

NODES, LAYERS, PARTS, PLACE = 8, 2, 2, 4


def main(out):
    assert teach.REACH == 24 and teach.STRAIGHT
    dice = np.random.default_rng(1)
    # Steps of 3, 13, -20 and 30 semitones: inside the old bounds, over the leap's old one, over both old ones, over the new one.
    notes = np.array([[0.10, 0.34, 60], [0.34, 0.50, 63], [0.50, 0.74, 76], [0.80, 1.00, 56], [1.00, 1.30, 86]])
    kind = teach.KINDS[1]
    count = 72
    score, now = teach.phrases.knows(notes * [100, 100, 1], count * teach.phrases.STEP, kind, "normal")
    loud = np.array([-7.0, 0.0, 4.0, 10.0, 2.0])
    score[:, teach.TOLD] = teach.of_notes(notes * [100, 100, 1], loud, count)
    # A pitch that is late at every note, so that it hears every distance.
    curves = np.stack([now[np.maximum(np.arange(count) - 3, 0)] + dice.normal(0, 0.2, count), dice.uniform(-6, 4, count), dice.uniform(-4, 4, count)], 1).astype(np.float32)
    torch.manual_seed(1)
    net = Performer(score.shape[1], NODES, LAYERS, mix=PARTS, who=PLACE)
    half = {k: torch.tensor(np.float32(np.float16(v.numpy() if "leave.weight" not in k else dice.normal(0, 0.2, tuple(v.shape))))) for k, v in net.state_dict().items() if k != "moves"}
    net.load_state_dict({**half, "moves": net.moves})
    net.eval()
    place = np.float32([0.3, -0.2, 0.5, 0.1])
    before = torch.tensor(np.concatenate([np.tile([[now[0], -30.0, 0.0]], (3, 1)), curves[:-1]]), dtype=torch.float32)[None]
    with torch.no_grad():
        heard = net.heard(before[:, 2:], (before[:, 1:-1], before[:, :-2]), torch.tensor(now)[None])
        got, _ = net(torch.tensor(score)[None], torch.tensor(place)[None, None].expand(-1, count, -1), heard)
    state = {k: v.numpy() for k, v in half.items()}
    last = state["leave.weight"]
    all_ = [state["enter.weight"], state["enter.bias"]]
    for k in range(LAYERS):
        all_ += [state[f"rnn.{what}_{side}_l{k}"] for side in ("ih", "hh") for what in ("weight", "bias")]
    all_ += [np.concatenate([last[:, NODES:], last[:, :NODES]], 1), state["leave.bias"]]
    weights = np.concatenate([w.ravel() for w in all_])
    each = np.stack([score[np.searchsorted(np.arange(count) * 0.02 + 0.005, on)] for on in notes[:, 0]])[:, 27:]
    show = lambda x: [[float(f"{v:.7g}") for v in row] for row in np.asarray(x)]
    data = {"sizes": [score.shape[1] - 27, PLACE, NODES, LAYERS, PARTS], "leap": 24, "distance": 24, "weights": [float(w) for w in weights], "notes": notes.tolist(), "manner": show(each), "place": [float(f"{v:.7g}") for v in place]}
    data |= {"dynamic": loud.tolist(), "brighter": teach.BRIGHTER[kind], "laid": show(teach.whole(score, curves))}
    marks = np.array([-14.0, -10.0, -4.8, -2.0, 4.0])
    t = (np.arange(count) * teach.phrases.STEP + (teach.phrases.STEP - 1) / 2) / 100
    gain = np.interp(t, notes[:, :2].mean(1), marks - np.interp(marks, MARKS, DYNAMIC))
    data |= {"marks": marks.tolist(), "gain": [float(f"{v:.7g}") for v in gain]}
    data |= {"curves": show(curves), "told": show(score), "heard": show(heard[0]), "out": show(got[0])}
    Path(f"{out}.json").write_text("{\n" + ",\n".join(f'"{k}": {json.dumps(v)}' for k, v in data.items()) + "\n}\n")
    print(data["sizes"], len(weights), "weights;", count, "steps; distances heard", round(float(heard[..., 0].min()), 1), "to", round(float(heard[..., 0].max()), 1), "; leaps told", sorted({round(float(v) * 6, 1) for v in score[:, 8]}), "; out", round(float(got.min()), 2), "to", round(float(got.max()), 2))


if __name__ == "__main__":
    main(sys.argv[1])
