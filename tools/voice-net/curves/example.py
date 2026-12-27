"""One breath worked out for whoever plays the singers' performer elsewhere: `example.py RUN WHO TABLE OUT.json`. Made up, no recording: words, marks, a hairpin under the long note, rests.

`rows`: a step's 76 numbers (27 of the notes, 6 of the vowel, 10 of the manner, 12 marks, 3 of the rests, 18 of the words); `place`: 8. `first`: the seconds of the first step's first frame. `sung`: key, level, brightness of
each step with the chance left out: of the mixture the likeliest part's middle, clamped as `net.sing` does, no draw. `course`: dB laid on, brightness 0.85 of it. `heard`: `sung` with it, as frames of 0.01 s."""

import json
import sys
from pathlib import Path

import numpy as np
import torch

sys.path[:0] = [str(Path(__file__).resolve().parent.parent / x) for x in ("words", "singer")]
import asked
import signs
import words
from judge import frames, open_net
from phrases import LEAD, SINGERS, STEP, TAIL
from singers import SLOPE

TEXT = "tempo 60\nBb3:0.476=ˈdʊn Bb3:0.16=stɪç Bb3:0.315=ɡə Eb4:1.85=ˈdɛmpf z:1"
LOUD, RISE, RESTS = [0.0, 0.0, 3.0, 2.0], [0.0, 0.0, 0.0, 4.0], (1.0, 2.5)


def likeliest(net, score, now, who):
    net.draw = lambda out, dice, heat: (lambda parts: torch.take_along_dim(parts[1], parts[0].argmax(-1)[..., None, None], -2).squeeze(-2))(net.parts(out))
    return net.sing(torch.tensor(score)[None], torch.tensor(now)[None], who, 1)[0].numpy()


def main():
    run, who, table, out = sys.argv[1:]
    laid = signs.lay(signs.read(TEXT), signs.Table(table))[0]
    net = open_net(run, None, "cpu")
    shares = np.array([float(s.partition(":")[2] or 1) for s in who.split(",")])
    place = net.who(torch.tensor([SINGERS.index(s.partition(":")[0]) for s in who.split(",")])).detach()
    place = (torch.tensor(shares / shares.sum(), dtype=torch.float32)[:, None] * place).sum(0, keepdim=True)
    notes = words.notes_of(laid) * [100, 100, 1]
    first = int(notes[0, 0]) - LEAD
    notes = notes - [first, first, 0]
    length = (int(notes[-1, 1]) + TAIL) // STEP * STEP
    phrase, course = asked.asked(notes, length, "vibrato", LOUD, RISE, RESTS)
    sung = likeliest(net, phrase.score, phrase.now, place)
    heard = np.stack([sung[:, 0], sung[:, 1] + course, sung[:, 2] + SLOPE * course], 1)
    plain = lambda x: np.round(np.asarray(x, float), 5).tolist()
    say = {"who": who, "text": TEXT, "first": first / 100, "notes": plain(notes / [100, 100, 1]), "loud": LOUD, "hairpin": RISE, "rests": RESTS,
           "place": plain(place[0]), "rows": plain(phrase.score), "course": plain(course), "sung": plain(sung), "heard": plain(frames(heard))}
    Path(out).write_text(json.dumps(say, ensure_ascii=False))
    print(len(sung), "steps,", phrase.score.shape[1], "numbers each")


if __name__ == "__main__":
    main()
